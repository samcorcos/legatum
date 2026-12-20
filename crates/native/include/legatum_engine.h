// Legatum's engine as native code (crates/native). One call takes a JSON request and returns a JSON answer that the
// caller must hand back to legatum_engine_free. Call from one thread only (the app calls it on the main thread).
#ifndef LEGATUM_ENGINE_H
#define LEGATUM_ENGINE_H

#include <stdint.h>

// `owner` names the web view asking: each game answers only the web view that made it.
char *legatum_engine_call(uint32_t owner, const char *request);
// Drop every game web view `owner` holds (call when it goes away).
void legatum_engine_release(uint32_t owner);
void legatum_engine_free(char *answer);

// The map drawn natively by the Rust renderer (crates/render) into a CAMetalLayer, from a game the engine holds.
// Same thread as the engine calls. Sizes and points are in pixels.
typedef struct LegatumMap LegatumMap;
// NULL if the GPU cannot start. `metal_layer` must outlive the map.
LegatumMap *legatum_map_new(void *metal_layer, uint32_t width, uint32_t height);
void legatum_map_resize(LegatumMap *map, uint32_t width, uint32_t height);
// Show the game web view `owner` is playing, as its human player sees it. 1 if there is one, else 0.
int32_t legatum_map_show(LegatumMap *map, uint32_t owner);
void legatum_map_pan(LegatumMap *map, float dx, float dy);
void legatum_map_zoom(LegatumMap *map, float factor, float x, float y);
// Draw one frame; returns the CPU time it took in microseconds (at least 1), or 0 if no frame was submitted.
uint32_t legatum_map_render(LegatumMap *map);
// Draw and count one frame for the display refresh at `now` seconds. Returns the readout text when a second's
// figures are ready (valid until the next call), else NULL.
const char *legatum_map_frame(LegatumMap *map, double now);
// Paint the map with the art in `terrain_dir` (the web build's terrain/ folder) at `dpr` device pixels per point.
// 1 if the art loaded, else 0 (the map stays in flat colours). The painting is set up off the main thread.
int32_t legatum_map_set_art(LegatumMap *map, const char *terrain_dir, double dpr);
// 1 while a game is shown, 0 if there is none (never shown, or the game was closed).
int32_t legatum_map_showing(LegatumMap *map);
void legatum_map_free(LegatumMap *map);

#endif
