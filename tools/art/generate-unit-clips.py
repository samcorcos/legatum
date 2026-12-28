#!/usr/bin/env python3
"""Generate Image-to-Video (I2V) treadmill clips for Legatum unit sprites via Gemini Omni 1.2 Flash.

Uses Google's Interactions API (`gemini-omni-1.2-flash`, `v1beta`) with $GEMINI_API_KEY
against generativelanguage.googleapis.com (never prints or logs the key).

Usage:
  python3 tools/art/generate-unit-clips.py --unit spearman --keyframe path/to/still.png --out-dir /tmp/clips --dry-run
  python3 tools/art/generate-unit-clips.py --unit spearman --keyframe path/to/still.png --out-dir /tmp/clips --cycles idle move attack

Note: Gemini Omni 1.2 Flash outputs 16:9 or 9:16 at 24 fps (3-15s single-image; 3-10s first+last frame).
This script pads any square #FF00FF keyframe horizontally with flat #FF00FF to 16:9 (1280x720) before
submitting, and `tools/art/unit-sprite-sheet.py` crops/squares the decoded frames back cleanly.
Raw MP4 clips stay out of git (write them to a scratch/tmp dir or upload to R2 per sources-manifest.json).
"""
from __future__ import annotations

import argparse
import base64
import io
import json
import os
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from typing import Dict, List, Optional

API_HOST = "generativelanguage.googleapis.com"
API_BASE = f"https://{API_HOST}/v1beta"
DEFAULT_MODEL = "gemini-omni-1.2-flash"
KEY_RGB = (255, 0, 255)

TECHNICAL_TAIL_PAINTERLY = (
    "A single continuous shot, no scene cuts. "
    "Stays centred on the same spot and does not travel across the frame. "
    "Locked static camera, no zoom, no pan, flat solid bright magenta (#FF00FF) background "
    "with no glow, no light spill, and no ground shadow. "
    "Refined hand-painted historical miniature style matching the exact colours, brushwork, "
    "armour, weapon, and proportions of the input frame. Silent, no music, no speech, no text."
)

FACING_LOCK_SE = (
    "Always faces diagonally toward the bottom-right corner of the frame "
    "(oblique three-quarter front view from slightly above, keeping the exact angle of the first frame), "
    "never turning into a flat side profile or facing the camera."
)

UNIT_PROMPTS: Dict[str, Dict[str, str]] = {
    "spearman": {
        "idle": (
            "Animate this miniature standing idle in place in a subtle calm breathing loop: "
            "chest rises and falls slightly, round wooden shield and upright spear shift a fraction. No wind: the tunic hem and belt ends hang straight down and still. "
            "Both feet stay firmly planted on the exact same spot."
        ),
        "move": (
            "Game sprite animation on a treadmill: the bareheaded levy spearman in a plain linen tunic immediately "
            "marches in place and keeps marching steadily for the entire clip without slowing down or stopping. "
            "Rhythmic heel-to-toe stride in place, round plank shield held steady on his left arm, wooden spear carried "
            "vertical in his right fist, never tilting, always the same full length from butt to point, bobbing slightly with "
            "each step, tunic hem swaying naturally. No cloak, no helmet, no armour."
        ),
        "attack": (
            "Perform one crisp underarm spear thrust diagonally toward the bottom-right: his right hand swings the bronze "
            "spearhead forward and down until the spear is level at his hip, drives it straight out past the shield, then "
            "raises the spearhead back up to the exact starting ready pose. The spear is one rigid straight pole of constant "
            "length with its bronze point always at the front end, held only in his right hand. The round wooden shield stays on "
            "his left arm with its planked front and metal boss facing the viewer the whole time. "
            "Snappy anticipation, fast thrust, short controlled recovery. No cloak, no helmet, no armour."
        ),
    },
    "keshig": {
        "idle": (
            "Mounted horse archer waiting in place, subtle calm idle loop: the horse shifts weight gently, "
            "ears flick, tail and mane sway slightly, rider breathes steadily with bow at the ready. Hooves stay planted."
        ),
        "move": (
            "Game sprite animation on a treadmill: the Mongol horse archer's horse immediately canters in place "
            "at a steady rhythmic pace for the entire clip without slowing down or stopping, all four legs cycling "
            "naturally in a smooth four-beat gait, mane and tail flowing, rider balanced smoothly with composite bow steady."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the horse and rider stay the exact same size in the frame throughout. "
            "From the saddle, draws the composite bowstring smoothly back, looses one arrow without the camera following the arrow, "
            "and returns cleanly to the exact starting ready pose. Horse stays steady beneath the rider."
        ),
    },
    "field-cannon": {
        "idle": (
            "Artillery gunner and brass field cannon at the ready in place: subtle calm breathing loop, "
            "gunner shifts weight slightly with wooden rammer held upright, hand resting on the bronze barrel, "
            "cannon carriage and spoked wheels completely still."
        ),
        "move": (
            "Game sprite animation on a treadmill: the Napoleonic artilleryman walks steadily in place beside "
            "the wheeled brass field cannon as the carriage rolls forward at a slow, steady march pace for the entire clip, "
            "wooden spoked wheels turning slowly and smoothly, slight natural bounce of the carriage."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the gunner and cannon stay the exact same size in the frame throughout. "
            "The brass field cannon fires one shot diagonally toward the bottom-right: brief compact white gunpowder "
            "puff right at the muzzle (contained close to the barrel, never expanding across the frame), short sharp "
            "backward recoil of the bronze barrel and wheeled carriage, gunner braces and steps with the recoil, "
            "then carriage and gunner reset smoothly to the exact starting ready pose."
        ),
    },
    "scout": {
        "idle": (
            "Animate this scout miniature standing alert in place in a subtle calm breathing loop: "
            "chest rises and falls slightly, cloak and pack settle gently, head scans slightly while both feet stay firmly planted."
        ),
        "move": (
            "Game sprite animation on a treadmill: the agile scout immediately jogs/marches briskly in place and keeps moving steadily "
            "for the entire clip without slowing down or stopping, rhythmic light stride in place, cloak and pack swaying naturally."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the scout stays the exact same size in the frame throughout. "
            "Perform one quick forward slash/strike diagonally toward the bottom-right, then smoothly return to the exact starting ready pose."
        ),
    },
    "settler": {
        "idle": (
            "Animate this settler miniature waiting calmly in place in a subtle breathing loop: "
            "gentle weight shift, staff/pack and garments settle softly, feet stay firmly planted on the exact same spot."
        ),
        "move": (
            "Game sprite animation on a treadmill: the settler immediately walks steadily in place and keeps walking at a calm, rhythmic pace "
            "for the entire clip without slowing down or stopping, natural heel-to-toe walking stride with pack and staff swaying gently."
        ),
    },
    "archer": {
        "idle": (
            "Animate this miniature standing ready in place in a subtle calm breathing loop: "
            "chest rises and falls slightly, the wooden bow and the nocked arrow shift a fraction. No wind: the tunic hem and belt ends hang "
            "straight down and still. Both feet stay firmly planted on the exact same spot."
        ),
        "move": (
            "Game sprite animation on a treadmill: the bareheaded levy archer in a plain wool tunic immediately marches in place and keeps "
            "marching steadily for the entire clip without slowing down or stopping. Rhythmic heel-to-toe stride in place, wooden bow and nocked "
            "arrow held steady before him, always the same size, quiver at his hip bobbing slightly, tunic hem swaying naturally. "
            "No cloak, no helmet, no armour."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the archer stays the exact same size in the frame throughout "
            "and both feet stay planted on the exact same spot. "
            "He levels the wooden bow, draws the bowstring smoothly back to his cheek, looses the one arrow, which flies out to the right and is gone, "
            "then lowers the bow and returns cleanly to the exact starting ready pose. No cloak, no helmet, no armour."
        ),
    },
    "horseman": {
        "idle": (
            "Mounted levy horseman waiting in place, subtle calm idle loop: the pale dun horse shifts weight gently, "
            "ears flick, tail and mane sway slightly, rider breathes steadily with his plain wooden spear held level above his shoulder, "
            "round hide shield still on his back. All four hooves stay planted. No breath, no steam, no vapour, no dust."
        ),
        "move": (
            "Game sprite animation on a treadmill: the bareheaded horseman's pale dun horse immediately canters in place at a steady rhythmic pace "
            "for the entire clip without slowing down or stopping, all four legs cycling naturally in a smooth four-beat gait, mane and tail flowing. "
            "The wooden spear stays level above his right shoulder, always the same full length, round hide shield on his back. "
            "No helmet, no cloak, no armour, no saddle, no stirrups."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the horse and rider stay the exact same size in the frame throughout. "
            "From the horse's back, the rider draws his raised right hand back, then stabs the spear overhand forward and down toward the bottom-right past the "
            "horse's neck, never letting go of it, and draws it back up to the exact starting ready pose. The spear is one rigid straight pole of constant "
            "length with its bronze point always at the front end. No helmet, no cloak, no armour, no stirrups."
        ),
    },
    "phalangite": {
        "idle": (
            "Animate this armoured phalangite miniature standing in formation in a subtle calm breathing loop: "
            "chest rises and falls slightly, long sarissa pike and round bronze shield shift a fraction, both feet stay firmly planted."
        ),
        "move": (
            "Game sprite animation on a treadmill: the armoured phalangite immediately marches steadily in place and keeps marching "
            "for the entire clip without slowing down or stopping, disciplined heavy infantry stride with shield steady and long pike bobbing slightly."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the phalangite stays the exact same size in the frame throughout. "
            "Braces behind the shield and delivers one crisp forward thrust with the long sarissa pike diagonally toward the bottom-right, "
            "then smoothly withdraws to the exact starting ready pose."
        ),
    },
    "composite-archer": {
        "idle": (
            "Animate this classical composite archer miniature standing ready in place in a subtle calm breathing loop: "
            "chest rises and falls slightly, recurve bow and quiver shift a fraction, both feet stay firmly planted."
        ),
        "move": (
            "Game sprite animation on a treadmill: the composite archer immediately marches steadily in place and keeps marching "
            "for the entire clip without slowing down or stopping, rhythmic stride in place with recurve bow held steady."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the composite archer stays the exact same size in the frame throughout. "
            "Draws the recurve composite bowstring smoothly back, looses one arrow diagonally toward the bottom-right without the camera following the arrow, "
            "and returns cleanly to the exact starting ready pose."
        ),
    },
    "cataphract": {
        "idle": (
            "Heavy armoured cataphract waiting in place, subtle calm idle loop: the barded warhorse shifts weight gently, "
            "head nods slightly, armoured rider breathes steadily with long kontos lance at the ready. Hooves stay planted."
        ),
        "move": (
            "Game sprite animation on a treadmill: the heavy barded warhorse immediately trots/canters steadily in place "
            "for the entire clip without slowing down or stopping, powerful rhythmic four-beat gait, armoured rider balanced with lance steady."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the barded warhorse and rider stay the exact same size in the frame throughout. "
            "Rider couches and drives the long lance forward in one crisp thrust diagonally toward the bottom-right, then smoothly recovers to the exact starting ready pose."
        ),
    },
    "pikeman": {
        "idle": (
            "Animate this medieval militia pikeman miniature standing ready in place in a subtle calm breathing loop: "
            "chest rises and falls slightly, while both arms and the long pike stay almost perfectly still at exactly the same height and exactly the same slight downward angle: the pike never swings, tips up or tips down. No wind: the wool surcoat and belt end "
            "hang straight down and still. Both feet stay firmly planted on the exact same spot."
        ),
        "move": (
            "Game sprite animation on a treadmill: the medieval militia pikeman in an iron skull cap, mail and a plain blue wool surcoat "
            "immediately marches in place to the right and keeps marching for the entire clip without slowing down or stopping. Sturdy "
            "heel-to-toe march in place, always the same size, the long pike held level at shoulder height in both hands, always the same "
            "full length, bobbing slightly, surcoat hem swaying naturally. No plate armour, no shield."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the pikeman stays the exact same size in the frame throughout "
            "and both feet stay planted on the exact same spot. "
            "He draws the long pike well back past his ear, then jabs it forward in one crisp short push that ends only a hand's breadth beyond "
            "where the point started, both elbows still bent, always the same full length, then smoothly returns it to the exact starting ready pose."
        ),
    },
    "crossbowman": {
        "idle": (
            "Animate this medieval crossbowman miniature standing ready in place in a subtle calm breathing loop: "
            "chest rises and falls slightly, loaded crossbow and pavise/gear shift a fraction, both feet stay firmly planted."
        ),
        "move": (
            "Game sprite animation on a treadmill: the medieval crossbowman immediately marches steadily in place and keeps marching "
            "for the entire clip without slowing down or stopping, rhythmic heel-to-toe stride with crossbow held steady."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the crossbowman stays the exact same size in the frame throughout. "
            "Raises and aims the crossbow diagonally toward the bottom-right, snaps the bowstring forward to loose one bolt without the camera following the bolt, "
            "and returns cleanly to the exact starting ready pose."
        ),
    },
    "knight": {
        "idle": (
            "Armoured medieval knight on barded warhorse waiting in place, subtle calm idle loop: the warhorse shifts weight gently, "
            "plume and caparison sway slightly, knight holds lance and shield steady. Hooves stay planted."
        ),
        "move": (
            "Game sprite animation on a treadmill: the armoured medieval knight's barded warhorse immediately canters steadily in place "
            "for the entire clip without slowing down or stopping, powerful four-beat gallop/canter, plume and caparison flowing naturally."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the knight and warhorse stay the exact same size in the frame throughout. "
            "The knight lowers and thrusts the lance forward in one crisp charge strike diagonally toward the bottom-right, then smoothly recovers to the exact starting ready pose."
        ),
    },
    "musketman": {
        "idle": (
            "Renaissance musketman standing at the ready in place: subtle calm breathing loop, "
            "gentle shift of weight in boots, flintlock musket held steady across chest, feather/cloak barely stirring."
        ),
        "move": (
            "Game sprite animation on a treadmill: Renaissance musketman marching steadily in place "
            "at a disciplined infantry pace for the entire clip, musket carried diagonally, natural alternating boot stride."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the soldier stays the exact same size in the frame throughout. "
            "Raises the musket to shoulder, fires one sharp shot toward the right with a brief compact muzzle flash and small smoke puff close to the barrel, "
            "absorbs light recoil, then returns cleanly to the exact starting ready pose."
        ),
    },
    "arquebusier": {
        "idle": (
            "Renaissance arquebusier standing at the ready in place: subtle calm breathing loop, "
            "matchlock arquebus resting steadily on its forked rest, morion helmet and shoulders barely shifting."
        ),
        "move": (
            "Game sprite animation on a treadmill: Renaissance arquebusier marching steadily in place "
            "at an even infantry pace for the entire clip, carrying arquebus and rest cleanly, alternating boot stride."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the soldier stays the exact same size in the frame throughout. "
            "Braces the matchlock arquebus on its rest, fires one shot toward the right with a brief compact muzzle flash and tiny smoke puff right at the barrel, "
            "takes light recoil, then resets cleanly to the exact starting ready pose."
        ),
    },
    "cuirassier": {
        "idle": (
            "Mounted armored cuirassier on warhorse at the ready in place: subtle calm breathing loop, "
            "horse shifts weight slightly and twitches ears and tail, armored rider holds reins and sword steady."
        ),
        "move": (
            "Game sprite animation on a treadmill: armored cuirassier and warhorse trotting steadily in place "
            "with a smooth rhythmic four-beat horse gait for the entire clip, steel cuirass glinting, rider steady in the saddle."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; horse and rider stay the exact same size in the frame throughout. "
            "Rider leans forward from the saddle and delivers one crisp sweeping sword slash toward the right, "
            "horse surges slightly in place, then both return cleanly to the exact starting ready pose."
        ),
    },
    "rifleman": {
        "idle": (
            "Industrial-era rifleman standing at the ready in place: subtle calm breathing loop, "
            "gentle shift of weight in boots, bayoneted rifle held steadily across body."
        ),
        "move": (
            "Game sprite animation on a treadmill: Industrial-era rifleman marching briskly in place "
            "at a steady infantry pace for the entire clip, rifle held at port arms, crisp alternating boot stride."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the soldier stays the exact same size in the frame throughout. "
            "Shoulders the rifle and fires one crisp shot toward the right with a brief compact muzzle flash right at the barrel, "
            "takes light recoil, then returns cleanly to the exact starting ready pose."
        ),
    },
    "cavalry": {
        "idle": (
            "Industrial-era cavalryman on horse at the ready in place: subtle calm breathing loop, "
            "horse shifts weight gently and swishes tail, rider sits steady in the saddle with sabre/carbine ready."
        ),
        "move": (
            "Game sprite animation on a treadmill: Industrial-era cavalryman and horse cantering steadily in place "
            "with a smooth rhythmic gait for the entire clip, rider balanced in the saddle."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; horse and rider stay the exact same size in the frame throughout. "
            "Rider leans forward in the saddle and executes one decisive sabre slash toward the right, "
            "horse surges briefly in place, then both return cleanly to the exact starting ready pose."
        ),
    },
    "trench-infantry": {
        "idle": (
            "WWI trench infantryman standing at the ready in place: subtle calm breathing loop, "
            "steel helmet and greatcoat barely shifting, bayoneted bolt-action rifle held steady."
        ),
        "move": (
            "Game sprite animation on a treadmill: WWI trench infantryman marching steadily forward in place "
            "in a low combat stride for the entire clip, rifle held ready at hip/chest, alternating boots."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the soldier stays the exact same size in the frame throughout. "
            "Braces and fires one sharp rifle shot toward the right with a brief compact muzzle flash right at the barrel (or short bayonet thrust), "
            "then returns cleanly to the exact starting ready pose."
        ),
    },
    "howitzer": {
        "idle": (
            "WWI heavy howitzer artillery piece idling at the ready in place: "
            "the heavy gun barrel visibly elevates and depresses smoothly on its recoil cradle as if sighting a target, "
            "elevation handwheel turning slightly, while the spoked wheels and split trail stay firmly planted on the exact same spot. "
            "No smoke, no haze, no dust, crisp solid edges."
        ),
        "move": (
            "Game sprite animation on a treadmill: WWI howitzer rolling steadily forward in place at a slow march pace "
            "for the entire clip, heavy wheels turning smoothly with slight natural suspension bounce."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the howitzer stays the exact same size in the frame throughout. "
            "Fires one heavy shell diagonally toward the right: brief compact muzzle flash and small smoke puff right at the barrel tip (never expanding across the frame), "
            "crisp backward hydraulic recoil of the barrel and carriage, then resets smoothly to the exact starting ready pose."
        ),
    },
    "landship": {
        "idle": (
            "WWI rhomboid landship tank idling heavily in place: "
            "rhythmic mechanical engine rock and visible hull vibration on its suspension, "
            "side sponson gun barrel visibly pivots and elevates slightly as if scanning a target, "
            "tracks stay firmly anchored on the exact same spot. "
            "No smoke, no exhaust, no steam, crisp solid edges."
        ),
        "move": (
            "Game sprite animation on a treadmill: WWI rhomboid landship tank clanking steadily forward in place "
            "for the entire clip, continuous armored track treads cycling smoothly around the hull with slight heavy pitch."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the landship stays the exact same size in the frame throughout. "
            "Sponson gun fires one crisp shot toward the right with a brief compact muzzle flash right at the barrel tip, "
            "hull rocks back slightly from recoil, then settles smoothly back to the exact starting pose."
        ),
    },
    "infantry": {
        "idle": (
            "Modern WWII-era infantry soldier standing at the ready in place: subtle calm breathing loop, "
            "gentle weight shift in combat boots, rifle held ready across chest."
        ),
        "move": (
            "Game sprite animation on a treadmill: Modern infantry soldier advancing steadily in place "
            "at a brisk tactical jog/march for the entire clip, rifle held ready, crisp alternating boots."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the soldier stays the exact same size in the frame throughout. "
            "Shoulders the rifle and fires a short crisp burst toward the right with a brief compact muzzle flash right at the barrel, "
            "absorbs light recoil, then returns cleanly to the exact starting ready pose."
        ),
    },
    "artillery": {
        "idle": (
            "Modern towed artillery gun idling at the ready in place: "
            "the long gun barrel visibly elevates and depresses smoothly on its hydraulic cradle as if sighting a target, "
            "while the rubber-tired wheels and split trails stay firmly anchored on the exact same spot. "
            "No smoke, no haze, no dust, crisp solid edges."
        ),
        "move": (
            "Game sprite animation on a treadmill: Modern artillery carriage rolling steadily forward in place "
            "at a steady pace for the entire clip, wheels rotating smoothly with slight suspension bounce."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the artillery piece stays the exact same size in the frame throughout. "
            "Fires one shell diagonally toward the right: brief compact muzzle flash and small smoke puff right at the muzzle brake (contained near the barrel), "
            "sharp backward barrel recoil on the cradle, then resets smoothly to the exact starting ready pose."
        ),
    },
    "tank": {
        "idle": (
            "WWII battle tank idling in place: subtle mechanical engine thrum, slight antenna sway, "
            "hull and turret steady."
        ),
        "move": (
            "Game sprite animation on a treadmill: WWII battle tank rolling steadily forward in place "
            "for the entire clip, road wheels spinning and steel treads cycling smoothly with subtle suspension rock."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the tank stays the exact same size in the frame throughout. "
            "Main turret cannon fires one shell toward the right: brief compact muzzle flash and small smoke puff right at the barrel tip (never filling the frame), "
            "crisp barrel recoil and slight hull rock, then settles smoothly back to the exact starting pose."
        ),
    },
    "barbarian-scout": {
        "idle": (
            "Barbarian scout kneeling at the ready in place: subtle calm breathing loop, "
            "fur cloak and hair barely stirring, glancing watchfully forward."
        ),
        "move": (
            "Game sprite animation on a treadmill: rugged barbarian scout jogging swiftly in place "
            "at a crouched stealthy stride for the entire clip, furs bouncing naturally."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the scout stays the exact same size in the frame throughout. "
            "Draws the hand axe and delivers one quick fierce chop toward the right, then returns cleanly to the exact starting pose."
        ),
    },
    "barbarian-spearman": {
        "idle": (
            "Barbarian spearman standing at the ready in place: subtle calm breathing loop, "
            "oval painted shield and spear held steadily, fur cloak barely stirring."
        ),
        "move": (
            "Game sprite animation on a treadmill: barbarian spearman marching/jogging steadily in place "
            "for the entire clip, shield and spear carried at the ready, alternating stride."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the warrior stays the exact same size in the frame throughout. "
            "Lunges forward behind the oval shield and thrusts the spear sharply toward the right, then recovers cleanly to the exact starting ready pose."
        ),
    },
    "barbarian-archer": {
        "idle": (
            "Barbarian archer standing at the ready in place: subtle calm breathing loop, "
            "fur cloak barely shifting, wooden bow held steadily."
        ),
        "move": (
            "Game sprite animation on a treadmill: barbarian archer jogging nimbly in place "
            "for the entire clip, bow carried forward, alternating stride."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the archer stays the exact same size in the frame throughout. "
            "Draws the wooden bow smoothly back, looses one arrow toward the right without camera movement, and returns cleanly to the exact starting ready pose."
        ),
    },
    "barbarian-pikeman": {
        "idle": (
            "Barbarian pikeman standing at the ready in place: subtle calm breathing loop, "
            "long pike held diagonally steady, gambeson and helmet barely shifting."
        ),
        "move": (
            "Game sprite animation on a treadmill: barbarian pikeman marching steadily in place "
            "for the entire clip, long pike carried diagonally, alternating boot stride."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the soldier stays the exact same size in the frame throughout. "
            "Levels the long pike and drives one sharp forward thrust toward the right, then recovers cleanly to the exact starting ready pose."
        ),
    },
    "barbarian-crossbowman": {
        "idle": (
            "Barbarian crossbowman standing at the ready in place: subtle calm breathing loop, "
            "hooded cloak barely stirring, heavy crossbow held steadily."
        ),
        "move": (
            "Game sprite animation on a treadmill: barbarian crossbowman marching steadily in place "
            "for the entire clip, crossbow carried at the ready, alternating stride."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the soldier stays the exact same size in the frame throughout. "
            "Raises the crossbow, aims and looses one bolt sharply toward the right without camera movement, then lowers cleanly to the exact starting ready pose."
        ),
    },
    "barbarian-musketman": {
        "idle": (
            "Kneeling barbarian musketman at the ready in place: subtle calm breathing loop, "
            "plumed hat and musket held steadily aimed right."
        ),
        "move": (
            "Game sprite animation on a treadmill: barbarian musketman advancing steadily in place "
            "in a rugged tactical stride for the entire clip, musket held ready."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the fighter stays the exact same size in the frame throughout. "
            "Fires one sharp musket shot toward the right with a brief compact muzzle flash and small smoke puff close to the barrel, "
            "absorbs recoil, then settles cleanly to the exact starting pose."
        ),
    },
    "barbarian-arquebusier": {
        "idle": (
            "Kneeling barbarian arquebusier with shooting fork at the ready in place: subtle calm breathing loop, "
            "arquebus resting steadily on its fork."
        ),
        "move": (
            "Game sprite animation on a treadmill: barbarian arquebusier advancing steadily in place "
            "carrying the arquebus and fork for the entire clip, alternating stride."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the fighter stays the exact same size in the frame throughout. "
            "Fires one shot diagonally toward the upper-right with a brief compact muzzle flash and small smoke puff right at the barrel tip, "
            "then resets cleanly to the exact starting ready pose."
        ),
    },
    "barbarian-rifleman": {
        "idle": (
            "Barbarian rifleman in tattered coat standing at the ready in place: subtle calm breathing loop, "
            "long coat hem barely stirring, rifle held steadily."
        ),
        "move": (
            "Game sprite animation on a treadmill: barbarian rifleman striding briskly in place "
            "for the entire clip, tattered coat fluttering, rifle held ready."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the fighter stays the exact same size in the frame throughout. "
            "Fires one crisp rifle shot toward the right with a brief compact muzzle flash close to the barrel, "
            "absorbs light recoil, then returns cleanly to the exact starting ready pose."
        ),
    },
    "barbarian-field-cannon": {
        "idle": (
            "Barbarian irregular gunner and wheeled field cannon at the ready in place: subtle calm breathing loop, "
            "gunner shifts weight slightly by the carriage handles, cannon and spoked wheels still."
        ),
        "move": (
            "Game sprite animation on a treadmill: barbarian gunner pushing the wheeled field cannon steadily forward in place "
            "for the entire clip, wooden spoked wheels turning smoothly."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the cannon and gunner stay the exact same size in the frame throughout. "
            "The cannon fires one shot toward the right with a brief compact muzzle flash and small smoke puff close to the barrel, "
            "short sharp carriage recoil, then resets smoothly to the exact starting ready pose."
        ),
    },
    "barbarian-trench-infantry": {
        "idle": (
            "Barbarian trench raider standing crouched at the ready in place: subtle calm breathing loop, "
            "greatcoat barely stirring, rifle and stick grenade held steadily."
        ),
        "move": (
            "Game sprite animation on a treadmill: barbarian trench raider charging steadily forward in place "
            "at a crouched sprint for the entire clip, greatcoat billowing lightly."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the fighter stays the exact same size in the frame throughout. "
            "Lunges and fires a sharp rifle shot (or hurls the stick grenade) toward the right with a brief compact flash, "
            "then returns cleanly to the exact starting ready pose."
        ),
    },
    "barbarian-howitzer": {
        "idle": (
            "Two-man barbarian mortar crew at the ready in place: subtle calm breathing loop, "
            "loader holds mortar shell poised above tube, gunner steadies bipod."
        ),
        "move": (
            "Game sprite animation on a treadmill: two-man barbarian mortar crew jogging steadily in place "
            "hauling the mortar forward for the entire clip."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the crew and mortar stay the exact same size in the frame throughout. "
            "Loader drops the shell into the mortar tube, firing a brief compact flash and small smoke puff diagonally up-right right at the muzzle, "
            "crew braces, then resets cleanly to the exact starting ready pose."
        ),
    },
    "barbarian-infantry": {
        "idle": (
            "Prone barbarian infantry rifleman at the ready in place: subtle calm breathing loop, "
            "rifle aimed steadily forward toward the right."
        ),
        "move": (
            "Game sprite animation on a treadmill: barbarian infantryman low-crawling steadily forward in place "
            "for the entire clip, alternating elbows and knees while keeping rifle forward."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the prone soldier stays the exact same size in the frame throughout. "
            "Fires a crisp rifle burst toward the right with a brief compact muzzle flash right at the barrel tip, "
            "absorbs light recoil, then settles cleanly to the exact starting ready pose."
        ),
    },
    "barbarian-artillery": {
        "idle": (
            "Two-man barbarian wheeled heavy gun crew idling actively at the ready in place: "
            "crouched gunner visibly adjusts the gun sight and shifts shoulders while breathing steadily, "
            "loader behind the trails shifts weight from foot to foot and glances alertly forward, "
            "gun barrel nudges slightly while spoked wheels remain anchored on the exact same spot."
        ),
        "move": (
            "Game sprite animation on a treadmill: two-man barbarian gun crew wheeling the heavy carriage steadily forward in place "
            "for the entire clip, spoked wheels turning smoothly."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the gun and crew stay the exact same size in the frame throughout. "
            "Gun fires one heavy shot toward the right with a brief compact muzzle flash and small smoke puff right at the barrel, "
            "crisp carriage recoil, then resets smoothly to the exact starting ready pose."
        ),
    },
    "barbarian-mechanised-infantry": {
        "idle": (
            "Improvised rusted armoured truck with top-turret gunner idling in place: subtle engine vibration, "
            "gunner shifts slightly behind machine gun, wheels still."
        ),
        "move": (
            "Game sprite animation on a treadmill: improvised rusted armoured truck rolling steadily forward in place "
            "for the entire clip, rubber tires spinning smoothly with light suspension bounce."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the armoured truck stays the exact same size in the frame throughout. "
            "Top-turret gunner fires a sharp burst from the machine gun toward the right with a brief compact muzzle flash close to the barrel, "
            "then settles cleanly to the exact starting ready pose."
        ),
    },
    "barbarian-rocket-artillery": {
        "idle": (
            "Improvised wheeled multi-tube rocket launcher idling in place: completely steady on spoked wheels and trails, "
            "subtle faint heat shimmer near tubes."
        ),
        "move": (
            "Game sprite animation on a treadmill: wheeled multi-tube rocket launcher rolling steadily forward in place "
            "for the entire clip, spoked wheels rotating smoothly with light bounce."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the launcher stays the exact same size in the frame throughout. "
            "Fires a brief compact rocket salvo flash diagonally toward the upper-right with a small contained smoke puff close to the tubes, "
            "carriage rocks slightly on its wheels, then settles smoothly back to the exact starting pose."
        ),
    },
    "mechanised-infantry": {
        "idle": (
            "Modern 8x8 armoured personnel carrier with dismounted infantry soldier idling alertly in place: "
            "the APC roof turret slowly pans left and right scanning the horizon with gentle diesel engine vibration, "
            "while the infantry soldier on the rear ramp clearly shifts weight, "
            "scans left and right, and raises/lowers the rifle slightly at the ready. "
            "Tires and boots stay anchored on the exact same spot. "
            "No smoke, no exhaust, no haze, crisp solid edges."
        ),
        "move": (
            "Game sprite animation on a treadmill: armoured 8x8 APC rolling steadily forward in place with all tires rotating smoothly "
            "and slight suspension bounce, while the accompanying infantry soldier jogs steadily beside it."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the APC and soldier stay the exact same size in the frame throughout. "
            "APC autocannon and soldier fire a crisp coordinated burst toward the right with brief compact muzzle flashes close to the barrels, "
            "then settle cleanly back to the exact starting ready pose."
        ),
    },
    "rocket-artillery": {
        "idle": (
            "Modern 6x6 rocket artillery launcher truck idling at the ready in place: "
            "the elevated multi-tube rocket launcher pod visibly elevates and depresses smoothly as if tracking a target, "
            "truck cab and chassis gently rock on the suspension with engine idle vibration, "
            "while all six rubber tires stay firmly anchored on the exact same spot. "
            "No smoke, no exhaust, no haze, crisp solid edges."
        ),
        "move": (
            "Game sprite animation on a treadmill: 6x6 rocket artillery launcher truck rolling steadily forward in place "
            "for the entire clip, heavy rubber tires spinning smoothly with gentle suspension bounce."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the truck stays the exact same size in the frame throughout. "
            "Launches a brief compact salvo flash from the elevated rocket tubes diagonally toward the upper-right with a small contained exhaust puff close to the launcher, "
            "truck rocks slightly on its suspension, then settles cleanly back to the exact starting pose."
        ),
    },
    "main-battle-tank": {
        "idle": (
            "Modern main battle tank idling alertly in place: "
            "the armoured turret and main cannon visibly traverse left and right scanning the sector, "
            "gentle turbine engine idle vibration on the suspension, "
            "while treads stay firmly anchored on the exact same spot. "
            "No smoke, no exhaust, no heat shimmer, crisp solid edges."
        ),
        "move": (
            "Game sprite animation on a treadmill: modern main battle tank driving steadily forward in place "
            "for the entire clip, road wheels spinning and treads cycling smoothly with slight suspension pitch."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the tank stays the exact same size in the frame throughout. "
            "Main turret gun fires one crisp round toward the right with a brief compact muzzle flash right at the barrel tip, "
            "smooth barrel recoil and subtle hull rock, then returns cleanly to the exact starting pose."
        ),
    },
    "hunter-killer": {
        "idle": (
            "Futuristic quadrupedal armored hunter-killer walker idling in place: subtle mechanical breathing/stabilizer hum, "
            "slight sensor turret micro-scan, four articulated legs planted steadily."
        ),
        "move": (
            "Game sprite animation on a treadmill: futuristic quadrupedal armored hunter-killer walker striding steadily forward in place "
            "with a crisp alternating four-legged mechanical gait for the entire clip."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the walker stays the exact same size in the frame throughout. "
            "Braces its four legs and fires a sharp burst from its top cannon toward the right with a brief compact energy/muzzle flash right at the barrel, "
            "absorbs crisp recoil, then returns cleanly to the exact starting ready pose."
        ),
    },
    "drone-swarm": {
        "idle": (
            "Three futuristic combat quadcopter drones hovering steadily in formation in place: "
            "gentle synchronized vertical hover bob, rotors spinning continuously, staying tightly grouped."
        ),
        "move": (
            "Game sprite animation on a treadmill: three combat quadcopter drones pitched slightly forward flying briskly in place "
            "in tight formation for the entire clip, rotors humming and subtle banking sway."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the drone formation stays the exact same size in the frame throughout. "
            "The three drones dip forward in unison and fire brief compact muzzle flashes diagonally toward the bottom-right, "
            "then hover smoothly back to the exact starting formation."
        ),
    },
    "autonomous-armour": {
        "idle": (
            "Futuristic unmanned autonomous battle tank idling in place: subtle mechanical vibration, "
            "sensor mast and low-profile turret steady, armored tracks stationary."
        ),
        "move": (
            "Game sprite animation on a treadmill: futuristic unmanned autonomous battle tank gliding steadily forward in place "
            "for the entire clip, armored tracks cycling smoothly with subtle active-suspension rock."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the tank stays the exact same size in the frame throughout. "
            "Fires one crisp high-velocity rail/cannon shot toward the right with a brief compact bright flash right at the muzzle, "
            "tight recoil recovery, then settles cleanly to the exact starting pose."
        ),
    },
    "spartan-hoplite": {
        "idle": (
            "Spartan hoplite standing at the ready in place: subtle calm breathing loop, "
            "bronze lambda shield and spear held steadily, crimson cloak barely stirring."
        ),
        "move": (
            "Game sprite animation on a treadmill: Spartan hoplite marching steadily in place "
            "at a disciplined phalanx pace for the entire clip, crimson cloak swaying lightly, alternating sandaled stride."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the soldier stays the exact same size in the frame throughout. "
            "Steps forward behind the bronze lambda shield and delivers one powerful overhand spear thrust toward the right, "
            "then recovers cleanly to the exact starting ready pose."
        ),
    },
    "eagle-warrior": {
        "idle": (
            "Aztec Eagle Warrior standing at the ready in place: subtle calm breathing loop, "
            "feathered eagle headdress and cloak gently shifting, macuahuitl club and round shield held ready."
        ),
        "move": (
            "Game sprite animation on a treadmill: Aztec Eagle Warrior jogging briskly in place "
            "at an agile warrior stride for the entire clip, feathers and tunic bouncing naturally."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the warrior stays the exact same size in the frame throughout. "
            "Lunges forward and swings the obsidian-edged macuahuitl club in one crisp fierce strike toward the right, "
            "then returns cleanly to the exact starting ready pose."
        ),
    },
    "chariot-archer": {
        "idle": (
            "Egyptian war chariot with two plumed horses, charioteer, and archer at the ready in place: "
            "subtle calm breathing loop, horses shift weight slightly and toss manes, chariot wheels still, archer holds bow ready."
        ),
        "move": (
            "Game sprite animation on a treadmill: Egyptian war chariot galloping steadily in place for the entire clip, "
            "both horses in a smooth synchronized stride, spoked wooden chariot wheels spinning smoothly."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the chariot and horses stay the exact same size in the frame throughout. "
            "Archer draws the bow smoothly back from the chariot platform, looses one arrow toward the right without camera movement, "
            "and returns cleanly to the exact starting ready pose while horses stay steady."
        ),
    },
    "legionary": {
        "idle": (
            "Roman Legionary standing at the ready in place: subtle calm breathing loop, "
            "rectangular scutum shield and gladius/pilum held steadily, slight weight shift in sandals."
        ),
        "move": (
            "Game sprite animation on a treadmill: Roman Legionary marching steadily in place "
            "at a disciplined legion pace for the entire clip, scutum shield held steady, crisp alternating stride."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the soldier stays the exact same size in the frame throughout. "
            "Braces behind the rectangular scutum shield and delivers one crisp forward gladius thrust toward the right, "
            "then recovers cleanly to the exact starting ready pose."
        ),
    },
    "gaesatae": {
        "idle": (
            "Celtic Gaesatae warrior standing at the ready in place: subtle calm breathing loop, "
            "oval chevron shield and spear held steadily, subtle shift of weight."
        ),
        "move": (
            "Game sprite animation on a treadmill: Celtic Gaesatae warrior charging/jogging steadily in place "
            "at a brisk athletic stride for the entire clip, shield and spear carried cleanly."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the warrior stays the exact same size in the frame throughout. "
            "Lunges forward with one fierce spear thrust toward the right, "
            "then recovers cleanly to the exact starting ready pose."
        ),
    },
    "peltast": {
        "idle": (
            "Athenian Peltast skirmisher standing at the ready in place: subtle calm breathing loop, "
            "crescent pelte shield and throwing javelin held ready, blue cloak barely stirring."
        ),
        "move": (
            "Game sprite animation on a treadmill: Athenian Peltast skirmisher jogging nimbly in place "
            "for the entire clip, cloak fluttering lightly, agile alternating stride."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the skirmisher stays the exact same size in the frame throughout. "
            "Cocks the throwing arm back, hurls one javelin crisply toward the right without the camera following it, "
            "then draws back cleanly to the exact starting ready pose."
        ),
    },
    "reislaufer": {
        "idle": (
            "Swiss Reislaufer pikeman standing at the ready in place: subtle calm breathing loop, "
            "plumed hat feathers barely stirring, long pike/halberd held steadily."
        ),
        "move": (
            "Game sprite animation on a treadmill: Swiss Reislaufer pikeman marching steadily in place "
            "at a crisp Renaissance pike-square pace for the entire clip, alternating boot stride."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the soldier stays the exact same size in the frame throughout. "
            "Lowers the pike/halberd and drives one crisp forward thrust toward the right, "
            "then recovers cleanly to the exact starting ready pose."
        ),
    },
    "tagmatic-soldier": {
        "idle": (
            "Byzantine Tagmatic soldier standing at the ready in place: subtle calm breathing loop, "
            "lamellar armor, kite shield, and raised spear held steadily."
        ),
        "move": (
            "Game sprite animation on a treadmill: Byzantine Tagmatic soldier marching steadily in place "
            "at a disciplined heavy-infantry pace for the entire clip, cloak swaying lightly."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the soldier stays the exact same size in the frame throughout. "
            "Steps forward behind the kite shield and delivers one crisp spear thrust toward the right, "
            "then returns cleanly to the exact starting ready pose."
        ),
    },
    "war-elephant": {
        "idle": (
            "Indian War Elephant with ornate barding, howdah, and riders standing at the ready in place: "
            "subtle calm breathing loop, ears flap gently, trunk sways slightly, riders steady in the howdah."
        ),
        "move": (
            "Game sprite animation on a treadmill: Indian War Elephant striding steadily forward in place "
            "with a heavy rhythmic four-legged gait for the entire clip, ornate cloth and howdah swaying naturally."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the war elephant stays the exact same size in the frame throughout. "
            "Surges forward in place swinging its tusks and raising its trunk in a fierce strike toward the right while the howdah rider thrusts down, "
            "then settles cleanly back to the exact starting ready pose."
        ),
    },
    "panzer": {
        "idle": (
            "German Panzer WWII tank idling in place: subtle mechanical engine vibration, "
            "turret and hull steady, treads stationary."
        ),
        "move": (
            "Game sprite animation on a treadmill: German Panzer WWII tank driving steadily forward in place "
            "for the entire clip, road wheels spinning and armored treads cycling smoothly with slight suspension pitch."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the tank stays the exact same size in the frame throughout. "
            "Turret main gun fires one crisp round toward the right with a brief compact muzzle flash right at the muzzle brake, "
            "sharp barrel recoil and slight hull rock, then settles cleanly back to the exact starting pose."
        ),
    },
    "cossack": {
        "idle": (
            "Russian Cossack cavalryman on a bay horse at the ready in place: subtle calm breathing loop, "
            "horse shifts weight gently, ears flick and tail swishes, rider sits steady in the saddle holding the long wooden lance upright."
        ),
        "move": (
            "Game sprite animation on a treadmill: Russian Cossack cavalryman and bay horse cantering steadily in place "
            "with a smooth rhythmic gait for the entire clip, rider balanced in the saddle with lance held steady."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; horse and rider stay the exact same size in the frame throughout. "
            "Rider leans forward in the saddle and drives one decisive forward lance thrust toward the right, "
            "horse surges briefly in place, then both return cleanly to the exact starting ready pose."
        ),
    },
    "warakaq": {
        "idle": (
            "Inca Warak'aq slinger standing at the ready in place: subtle calm breathing loop, "
            "braided sling with stone swaying gently in his raised right hand, round wooden shield steady in left hand, tunic barely stirring."
        ),
        "move": (
            "Game sprite animation on a treadmill: Inca Warak'aq slinger jogging nimbly in place "
            "for the entire clip, agile alternating sandaled stride, wooden shield and braided sling moving naturally."
        ),
        "attack": (
            "Strictly locked tripod camera with ZERO zoom out and ZERO camera movement; the warrior stays the exact same size in the frame throughout. "
            "Whirls the braided sling overhead and snaps one crisp stone cast toward the right without the camera following the projectile, "
            "then recovers cleanly to the exact starting ready pose."
        ),
    },
}


def redact_url(url: str) -> str:
    """Strip query parameters, fragments, and userinfo from a URL before logging or raising errors."""
    try:
        parts = urllib.parse.urlsplit(url)
    except ValueError:
        return "<invalid-url>"
    host = parts.hostname or ""
    if parts.port:
        host = f"{host}:{parts.port}"
    query = "<redacted>" if parts.query else ""
    return urllib.parse.urlunsplit((parts.scheme, host, parts.path, query, ""))


def is_approved_api_url(url: str) -> bool:
    """Return True only for HTTPS URLs targeting the approved Gemini API origin without userinfo."""
    try:
        parts = urllib.parse.urlsplit(url)
    except ValueError:
        return False
    return (
        parts.scheme == "https"
        and parts.hostname == API_HOST
        and parts.port in (None, 443)
        and parts.username is None
        and parts.password is None
    )


def is_safe_media_url(url: str) -> bool:
    """Return True only for HTTPS media URLs with a valid hostname and no embedded credentials."""
    try:
        parts = urllib.parse.urlsplit(url)
    except ValueError:
        return False
    return (
        parts.scheme == "https"
        and bool(parts.hostname)
        and parts.username is None
        and parts.password is None
    )


class _ValidatedRedirectHandler(urllib.request.HTTPRedirectHandler):
    """Redirect handler that enforces HTTPS and prevents API-key leakage across origins."""

    def __init__(self, *, require_approved_api: bool = False):
        super().__init__()
        self.require_approved_api = require_approved_api

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        resolved = urllib.parse.urljoin(req.full_url, newurl)
        if not is_safe_media_url(resolved):
            raise urllib.error.HTTPError(
                redact_url(resolved), code, "Refused redirect to non-HTTPS or unsafe destination", headers, fp
            )
        if self.require_approved_api and not is_approved_api_url(resolved):
            raise urllib.error.HTTPError(
                redact_url(resolved), code, "Refused API redirect outside approved Gemini API host", headers, fp
            )
        new_req = super().redirect_request(req, fp, code, msg, headers, resolved)
        if new_req is not None and not is_approved_api_url(resolved):
            for header_name in list(new_req.headers.keys()):
                if header_name.lower() == "x-goog-api-key":
                    del new_req.headers[header_name]
            for header_name in list(new_req.unredirected_hdrs.keys()):
                if header_name.lower() == "x-goog-api-key":
                    del new_req.unredirected_hdrs[header_name]
        return new_req


def _build_opener(*, require_approved_api: bool) -> urllib.request.OpenerDirector:
    return urllib.request.build_opener(_ValidatedRedirectHandler(require_approved_api=require_approved_api))


def api_key() -> str:
    k = os.environ.get("GEMINI_API_KEY", "").strip()
    if not k:
        raise RuntimeError("GEMINI_API_KEY is not set in the environment.")
    return k


def api_request(method: str, url: str, body: Optional[dict] = None, timeout: int = 180) -> bytes:
    """Send an authenticated request strictly to the approved HTTPS Gemini API origin."""
    if not is_approved_api_url(url):
        raise ValueError(f"Refused to send Gemini API key to unapproved destination: {redact_url(url)}")
    headers = {"x-goog-api-key": api_key()}
    data = None
    if body is not None:
        headers["Content-Type"] = "application/json"
        data = json.dumps(body).encode("utf-8")
    req = urllib.request.Request(url, data=data, headers=headers, method=method)
    opener = _build_opener(require_approved_api=True)
    try:
        with opener.open(req, timeout=timeout) as resp:
            return resp.read()
    except urllib.error.HTTPError as err:
        raise RuntimeError(f"HTTP {err.code} from {redact_url(url)}") from None
    except urllib.error.URLError:
        raise RuntimeError(f"Transport error contacting {redact_url(url)}") from None


def download_media(url: str, timeout: int = 180) -> bytes:
    """Download a returned media URI without leaking API credentials to third-party origins.

    Tries a credential-free HTTPS GET first. Only if that returns HTTP 401/403 AND the URL is
    on the approved Gemini API origin does it retry with the API key, stripping credentials on
    any cross-origin redirect (e.g. to a signed storage URL).
    """
    if not is_safe_media_url(url):
        raise ValueError(f"Refused to download media from non-HTTPS or unsafe destination: {redact_url(url)}")

    anon_opener = _build_opener(require_approved_api=False)
    anon_req = urllib.request.Request(url, method="GET")
    try:
        with anon_opener.open(anon_req, timeout=timeout) as resp:
            return resp.read()
    except urllib.error.HTTPError as err:
        if err.code not in (401, 403) or not is_approved_api_url(url):
            raise RuntimeError(f"HTTP {err.code} downloading media from {redact_url(url)}") from None
    except urllib.error.URLError:
        raise RuntimeError(f"Transport error downloading media from {redact_url(url)}") from None

    auth_opener = _build_opener(require_approved_api=False)
    auth_req = urllib.request.Request(url, headers={"x-goog-api-key": api_key()}, method="GET")
    try:
        with auth_opener.open(auth_req, timeout=timeout) as resp:
            return resp.read()
    except urllib.error.HTTPError as err:
        raise RuntimeError(f"HTTP {err.code} downloading authenticated media from {redact_url(url)}") from None
    except urllib.error.URLError:
        raise RuntimeError(f"Transport error downloading authenticated media from {redact_url(url)}") from None


def pad_keyframe_to_aspect(keyframe_path: str, aspect: str = "16:9") -> bytes:
    """Pad a square #FF00FF keyframe to 16:9 (1280x720) or 9:16 (720x1280) with flat #FF00FF."""
    from PIL import Image

    im = Image.open(keyframe_path).convert("RGB")
    target = (1280, 720) if aspect == "16:9" else (720, 1280)
    tw, th = target
    scale = min(tw / im.width, th / im.height)
    nw = max(1, int(round(im.width * scale)))
    nh = max(1, int(round(im.height * scale)))
    resized = im.resize((nw, nh), Image.LANCZOS)
    canvas = Image.new("RGB", target, KEY_RGB)
    canvas.paste(resized, ((tw - nw) // 2, th - nh))
    buf = io.BytesIO()
    canvas.save(buf, format="PNG", optimize=True)
    return buf.getvalue()


def build_prompt(unit: str, cycle: str, pin_end: bool) -> str:
    clause = UNIT_PROMPTS[unit][cycle]
    frame_note = (
        "Start from the first image and return seamlessly to the identical second image at the end of the clip. "
        if pin_end
        else "Start directly from the provided image and keep continuous motion through the end of the clip. "
    )
    return f"{frame_note}{clause} {FACING_LOCK_SE} {TECHNICAL_TAIL_PAINTERLY}"


def extract_video_from_interaction(data: dict) -> Optional[dict]:
    """Locate the generated video item inside an Interactions API response payload."""
    # Check top-level outputs / steps / output_video shapes.
    candidates: List[dict] = []
    for key in ("outputs", "steps"):
        items = data.get(key)
        if isinstance(items, list):
            for item in items:
                if not isinstance(item, dict):
                    continue
                if item.get("type") == "video":
                    candidates.append(item)
                content = item.get("content")
                if isinstance(content, list):
                    for part in content:
                        if isinstance(part, dict) and part.get("type") == "video":
                            candidates.append(part)
                elif isinstance(content, dict) and content.get("type") == "video":
                    candidates.append(content)
    return candidates[-1] if candidates else None


def generate_clip(
    model: str,
    unit: str,
    cycle: str,
    keyframe_path: str,
    out_path: str,
    duration_sec: int = 3,
    resolution: str = "720p",
    aspect_ratio: str = "16:9",
    pin_end: bool = False,
    seed: Optional[int] = None,
    dry_run: bool = False,
) -> dict:
    prompt = build_prompt(unit, cycle, pin_end=pin_end)
    if dry_run:
        return {
            "model": model,
            "endpoint": f"{API_BASE}/interactions",
            "unit": unit,
            "cycle": cycle,
            "out_path": out_path,
            "pin_end": pin_end,
            "response_format": {
                "type": "video",
                "delivery": "uri",
                "duration": f"{duration_sec}s",
                "resolution": resolution,
                "aspect_ratio": aspect_ratio,
            },
            "prompt": prompt,
        }

    img_bytes = pad_keyframe_to_aspect(keyframe_path, aspect=aspect_ratio)
    img_b64 = base64.b64encode(img_bytes).decode("ascii")
    img_part = {"type": "image", "data": img_b64, "mime_type": "image/png"}
    inputs: List[dict] = [img_part, img_part, {"type": "text", "text": prompt}] if pin_end else [img_part, {"type": "text", "text": prompt}]

    payload: dict = {
        "model": model,
        "input": inputs,
        "response_format": {
            "type": "video",
            "delivery": "uri",
            "duration": f"{duration_sec}s",
            "resolution": resolution,
            "aspect_ratio": aspect_ratio,
        },
        "background": True,
        "store": True,
    }
    if seed is not None:
        payload["generation_config"] = {"seed": seed}

    created = json.loads(api_request("POST", f"{API_BASE}/interactions", payload))
    interaction_id = created.get("id")
    if not interaction_id:
        raise RuntimeError(
            f"Unexpected Interactions response missing id (status={created.get('status')!r}, keys={sorted(created.keys())})"
        )
    print(f"[{unit}/{cycle}] interaction {interaction_id} started (status={created.get('status')})", flush=True)

    state = created
    while state.get("status") not in ("completed", "failed", "cancelled"):
        time.sleep(6)
        state = json.loads(api_request("GET", f"{API_BASE}/interactions/{interaction_id}"))
        print(f"[{unit}/{cycle}] status={state.get('status')}", flush=True)

    if state.get("status") != "completed":
        raise RuntimeError(f"Interaction {interaction_id} ended with status={state.get('status')!r}")

    vid = extract_video_from_interaction(state)
    if not vid:
        raise RuntimeError(
            f"No video output found in interaction {interaction_id} (status={state.get('status')!r}, keys={sorted(state.keys())})"
        )

    os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
    if vid.get("data"):
        raw_mp4 = base64.b64decode(vid["data"])
    elif vid.get("uri"):
        raw_mp4 = download_media(vid["uri"])
    else:
        raise RuntimeError(f"Video item missing data/uri: {list(vid.keys())}")

    with open(out_path, "wb") as fh:
        fh.write(raw_mp4)
    return {
        "model": model,
        "interaction_id": interaction_id,
        "unit": unit,
        "cycle": cycle,
        "out_path": out_path,
        "bytes": len(raw_mp4),
    }


def main() -> int:
    p = argparse.ArgumentParser(description="Generate unit animation clips via Gemini Omni 1.2 Flash Interactions API")
    p.add_argument("--model", default=DEFAULT_MODEL, help=f"Model ID (default: {DEFAULT_MODEL})")
    p.add_argument("--unit", choices=sorted(UNIT_PROMPTS), default="spearman")
    p.add_argument("--keyframe", required=True, help="960x960 #FF00FF reframed keyframe PNG")
    p.add_argument("--out-dir", required=True, help="Directory for output MP4 clips")
    p.add_argument("--cycles", nargs="+", choices=["idle", "move", "attack"], default=["idle", "move", "attack"])
    p.add_argument("--duration", type=int, default=3, help="Clip duration in seconds (3-10 for first/last frame)")
    p.add_argument("--resolution", choices=["360p", "720p", "1080p", "4k"], default="720p")
    p.add_argument("--aspect", choices=["16:9", "9:16"], default="16:9")
    p.add_argument("--seed", type=int, default=42)
    p.add_argument("--dry-run", action="store_true")
    args = p.parse_args()

    results = []
    for cycle in args.cycles:
        pin_end = cycle in ("idle", "attack")
        out_path = os.path.join(args.out_dir, f"{args.unit}_se_{cycle}.mp4")
        res = generate_clip(
            model=args.model,
            unit=args.unit,
            cycle=cycle,
            keyframe_path=args.keyframe,
            out_path=out_path,
            duration_sec=args.duration,
            resolution=args.resolution,
            aspect_ratio=args.aspect,
            pin_end=pin_end,
            seed=args.seed,
            dry_run=args.dry_run,
        )
        results.append(res)
    print(json.dumps(results, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
