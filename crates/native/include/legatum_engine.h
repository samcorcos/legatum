// Legatum's engine as native code (crates/native). One call takes a JSON request and returns a JSON answer that the
// caller must hand back to legatum_engine_free. Games live on the thread that made them (thread-local storage), so
// every call that touches a game (legatum_engine_*, legatum_map_*, legatum_client_*) must come from that one thread:
// the web view's bridge calls on the main thread, the native game screens on their own engine thread
// (mobile/ios/App/LegatumEngine/Sources/LegatumEngine/EngineThread.swift).
#ifndef LEGATUM_ENGINE_H
#define LEGATUM_ENGINE_H

#include <stddef.h>
#include <stdint.h>

// `owner` names the web view asking: each game answers only the web view that made it.
char *legatum_engine_call(uint32_t owner, const char *request);
// Drop every game web view `owner` holds (call when it goes away).
void legatum_engine_release(uint32_t owner);
void legatum_engine_free(char *answer);

// The map drawn natively by the Rust renderer (crates/render) into a CAMetalLayer, from a game the engine holds.
// Same thread as the engine calls that made the game it shows. Sizes and points are in pixels.
typedef struct LegatumMap LegatumMap;
// NULL if the GPU cannot start. `metal_layer` must outlive the map.
LegatumMap *legatum_map_new(void *metal_layer, uint32_t width, uint32_t height);
void legatum_map_resize(LegatumMap *map, uint32_t width, uint32_t height);
// Show the game web view `owner` is playing, as its human player sees it. 1 if there is one, else 0.
int32_t legatum_map_show(LegatumMap *map, uint32_t owner);
void legatum_map_pan(LegatumMap *map, float dx, float dy);
// The player tapped the map (call before the tap is worked out): fights still waiting to be shown play at once, and the
// camera then moves only to bring the new turn's first unit into sight. A pan does the same by itself, but leaves the
// camera alone.
void legatum_map_touch(LegatumMap *map);
// Reduce Motion (nonzero: on): a turn's fights show their outcome at once, with no motion.
void legatum_map_set_still(LegatumMap *map, int32_t still);
// Hide the advisor's ring on the map (nonzero: hidden) whenever the screens hide its tip (turn summary, Lens sheet,
// World map, tile look, Guide, or another sheet), so the tip and both rings show and hide together.
void legatum_map_set_advisor_hidden(LegatumMap *map, int32_t hidden);
// The screens' panels cover the top `top` and the bottom `foot` pixels of the map: the camera brings a fight into the
// part between them. Call when that changes.
void legatum_map_cover(LegatumMap *map, float top, float foot);
// Right after a turn ends: for how many more seconds its fights will play one after another (0: none do). The turn's
// summary and moments wait that long, or until the player touches the map.
double legatum_map_fights(LegatumMap *map);
// The tile under pixel (x, y), in axial coordinates. 1 if it is on the shown map (*q, *r set), else 0.
int32_t legatum_map_pick(LegatumMap *map, float x, float y, int32_t *q, int32_t *r);
// The tile a tap at pixel (x, y) means: as legatum_map_pick, but when the map has glided since a tap previewed a tile, a
// second tap on the same spot still means that tile. Call once for each tap.
int32_t legatum_map_tap(LegatumMap *map, float x, float y, int32_t *q, int32_t *r);
// Where the centre of the tile at axial (q, r) is drawn, in pixels of the layer (*x, *y; may be off screen). 1 if a
// map is shown, else 0.
int32_t legatum_map_place(LegatumMap *map, int32_t q, int32_t r, float *x, float *y);
// Bring the tile at axial (q, r) to the middle of the part of the map no panel covers: eased over a moment
// if animate, else at once. Asked before the new turn is on screen, it waits until their team's fights have been shown.
void legatum_map_focus(LegatumMap *map, int32_t q, int32_t r, int32_t animate);
void legatum_map_zoom(LegatumMap *map, float factor, float x, float y);
// Draw one frame; returns the CPU time it took in microseconds (at least 1), or 0 if no frame was submitted.
uint32_t legatum_map_render(LegatumMap *map);
// Draw and count one frame for the display refresh at `now` seconds. Returns the readout text when a second's
// figures are ready (valid until the next call), else NULL.
const char *legatum_map_frame(LegatumMap *map, double now);
// After each frame: what the map asks to hear, as JSON (valid until the next call), or NULL when nothing changed.
// `battle` (a list of {file, gain, rate, delay in seconds}) replaces every battle sound playing or still to come;
// `land` is the land or sea loop from now on ("" for none). Either may be absent. Files are under public/audio.
const char *legatum_map_sounds(LegatumMap *map);
// How many frames the map has presented. A frame presented after a change to the shown game was drawn from it.
uint64_t legatum_map_presented(LegatumMap *map);
// Paint the map with the art in `terrain_dir` (the web build's terrain/ folder) at `dpr` device pixels per point.
// 1 if the art loaded, else 0 (the map stays in flat colours). The painting is set up off the main thread.
int32_t legatum_map_set_art(LegatumMap *map, const char *terrain_dir, double dpr);
// 1 while a game is shown, 0 if there is none (never shown, or the game was closed).
int32_t legatum_map_showing(LegatumMap *map);
void legatum_map_free(LegatumMap *map);
// The world map (the phone's minimap, crates/native/src/worldmap.rs): the shown game as its player knows it, fitted
// into max_w x max_h points at dpr pixels a point, the player's cities under attack ringed and the map's view framed.
// Opaque RGBA pixels (premultiplied), *width x *height; free with legatum_map_minimap_free. NULL with no game shown.
uint8_t *legatum_map_minimap(LegatumMap *map, float max_w, float max_h, double dpr, uint32_t *width, uint32_t *height);
void legatum_map_minimap_free(uint8_t *pixels, uint32_t width, uint32_t height);
// Centre the map on the point under (x, y) points of the world map drawn at max_w x max_h: eased if animate, else
// at once (a drag follows the finger).
void legatum_map_minimap_go(LegatumMap *map, float max_w, float max_h, float x, float y, int32_t animate);

// The native game screens' session (crates/native/src/session.rs): one local game plus the player's
// selection, previews and this turn's orders. Same thread as the engine calls. Its game is shown by
// legatum_map_show(map, LEGATUM_CLIENT_OWNER), with the session's selection, reach, route and pending orders
// drawn over it; the map follows them by itself after each legatum_client_call.
#define LEGATUM_CLIENT_OWNER 0xFFFFFFFFu
typedef struct LegatumClient LegatumClient;
// Start a game from GameSetup JSON (the first human seat plays). NULL on failure, with the reason in
// *error when error is not NULL (free it with legatum_engine_free).
LegatumClient *legatum_client_new(const char *setup_json, char **error);
// Continue a saved game: `len` bytes of a legatum-save envelope (the web's format) or an engine save.
LegatumClient *legatum_client_load(const uint8_t *save, size_t len, char **error);
// One request, e.g. {"m":"tap","hex":{"q":3,"r":4}}, answered {"ok":true,"v":snapshot} or
// {"ok":false,"e":message}. Free the answer with legatum_engine_free.
char *legatum_client_call(LegatumClient *client, const char *request);
// The game as a legatum-save envelope with this turn's orders, stamped saved_at_ms (ms since 1970, UTC).
// NULL on failure. Free it with legatum_engine_free.
char *legatum_client_save(LegatumClient *client, int64_t saved_at_ms);
void legatum_client_free(LegatumClient *client);
// Open a save file the player chose (len bytes, the web's Save to file format): a new game, or NULL with the
// player's line saying why not in *error (not a save, damaged, older rules, other players).
LegatumClient *legatum_client_open_file(const uint8_t *text, size_t len, char **error);
// The human seats in a save file's len bytes, 0 when it is not a save. Any thread. A file with more than one is
// hosted online (legatum_online_choose_save), not opened.
uint32_t legatum_save_humans(const uint8_t *text, size_t len);

// The app's autosaves (crates/native/src/saves.rs): files in folder `dir`, the newest game's newest turns and
// the game before it. legatum_client_autosave keeps this moment (this turn's orders included), 1 if kept.
int32_t legatum_client_autosave(LegatumClient *client, const char *dir, int64_t saved_at_ms);
// Continue the newest saved game (its newest turn that loads). NULL on failure, with the reason in *error.
LegatumClient *legatum_client_continue(const char *dir, char **error);
// The "Load an earlier turn" page as JSON ({"leaving","turns":[{"turn","detail","forecast"}],"empty"}): this
// game's kept turns before this one, newest first, timed against now_ms in a zone utc_offset_s east of UTC.
char *legatum_client_earlier_turns(LegatumClient *client, const char *dir, int64_t now_ms, int32_t utc_offset_s);
// Go back to the start of this game's kept turn `turn`: a new session (free the old one), or NULL with the
// player's line in *error and the old session untouched.
LegatumClient *legatum_client_load_earlier(LegatumClient *client, const char *dir, uint32_t turn, int64_t now_ms,
                                           char **error);
// Game uploads (crates/native/src/feedback.rs): when this moment is one of the web's checkpoints (the start, each of
// the first five ended turns, every fifth after, the end), write the game's public record, gzipped, as
// dir/<game id>.json.gz for the app to send. 1 if a record was queued, 0 if none is due, -1 if it could not be written.
int32_t legatum_client_queue_upload(LegatumClient *client, const char *dir);
// Live game feedback: `set` 1 turns it on for this game, 0 off, -1 only asks. Returns 1 if it is on, else 0. Saves
// keep it, so Continue turns it back on.
int32_t legatum_client_feedback(LegatumClient *client, int32_t set);
// Keep one spoken note (text only), stamped with this turn, now_ms and what the player is looking at; saved with
// the game and uploaded with its record. Returns how many notes the game has.
int32_t legatum_client_add_note(LegatumClient *client, const char *text, int64_t now_ms);
// Take back the last note. Returns how many are left.
int32_t legatum_client_drop_last_note(LegatumClient *client);
// The last note's text, or NULL if there is none. Free it with legatum_engine_free.
char *legatum_client_last_note(LegatumClient *client);
// Write your people's seal as a PNG of px device pixels to out_path (white, its shape in the alpha), from the
// art beside terrain_dir (the web build's terrain/ folder). 1 if written, else 0.
int32_t legatum_client_seal(LegatumClient *client, const char *terrain_dir, uint32_t px, const char *out_path);
// Draw an icon of the web's set ("yield-food", "mark-heal", "faction-rome") into rgba, px x px premultiplied RGBA
// (white, its shape in the alpha; room for px * px * 4 bytes, px at most 1024), from the art beside terrain_dir. 1 if
// drawn, else 0. It touches no game, so any thread may call it.
int32_t legatum_icon(const char *terrain_dir, const char *name, uint32_t px, uint8_t *rgba);
// These two touch no game, so any thread may call them. The newest save's record as JSON ({"campaign",
// "turn","savedAt","label","faction","humans","finished"}), or NULL if there is none; free it with legatum_engine_free.
char *legatum_saves_latest(const char *dir);
// Keep a save the classic screens made: meta_json is its record less the text, text its len bytes. 1 if kept.
int32_t legatum_saves_keep(const char *dir, const char *meta_json, const uint8_t *text, size_t len);

// Signing in and synced games (crates/native/src/cloud.rs): what to send to the accounts server and what its answers
// mean; the app sends it and holds the session token. saves_dir is the autosaves' folder, state_dir its own. It lives
// as long as the app. One JSON request, one JSON answer (free it with legatum_engine_free). Any thread, one call at a
// time.
typedef struct LegatumCloud LegatumCloud;
LegatumCloud *legatum_cloud_new(const char *saves_dir, const char *state_dir);
char *legatum_cloud_call(LegatumCloud *cloud, const char *request);
// Engine thread: the request telling legatum_cloud_call this game was just kept. Free it with legatum_engine_free.
char *legatum_client_cloud_note(LegatumClient *client);
// Engine thread: open a downloaded synced game under its campaign id, checked as legatum_client_open_file does.
LegatumClient *legatum_client_open_synced(const uint8_t *text, size_t len, const char *campaign, char **error);
// Online games (crates/native/src/online.rs): the game list, hosting on this phone, the game room and the game with
// other humans. Rust keeps all of it; the app moves bytes and draws. Each answer is {"ok":true,"v":OnlineView}: what
// to draw, the one WebSocket wanted now ("socket": a new "gen" means close the old one and open this) and the web
// requests to make ("http"). Free answers with legatum_engine_free. Call everything on the engine thread.
typedef struct LegatumOnline LegatumOnline;
// Start from {"relay","build","rules_version","protocol","name","kept"}; NULL if the config cannot be read.
LegatumOnline *legatum_online_new(const char *config_json);
// One request ({"m":"tick"}, {"m":"host"}, {"m":"opened","gen":1}, ...), now_ms on any steady clock.
char *legatum_online_call(LegatumOnline *online, const char *request_json, double now_ms);
// One message from the socket of generation gen: text for a guest, a binary frame for a host.
char *legatum_online_receive(LegatumOnline *online, uint32_t gen, const uint8_t *bytes, size_t len, double now_ms);
// The next message to send on the wanted socket (*len bytes), or NULL; free it with legatum_online_free_bytes.
uint8_t *legatum_online_take_out(LegatumOnline *online, size_t *len);
void legatum_online_free_bytes(uint8_t *bytes, size_t len);
// The game screen's session once the game started, else NULL. The online object owns it: use it with
// legatum_client_call and the other session calls, never legatum_client_free.
LegatumClient *legatum_online_client(LegatumOnline *online);
// Multiplayer's Host a saved game: choose a save file's len bytes (a picked file or a downloaded synced game) to host,
// answered as legatum_online_call; one that cannot be hosted is the view's "notice". An autosave is chosen with the
// request {"m":"choose_autosave","dir","campaign","turn"}, and {"m":"host"} then hosts the chosen save.
char *legatum_online_choose_save(LegatumOnline *online, const uint8_t *text, size_t len, double now_ms);
// The host's Save to file: the hosted game as a save file's text, stamped saved_at_ms, or NULL with the reason in
// *error (free both with legatum_engine_free).
char *legatum_online_save(LegatumOnline *online, int64_t saved_at_ms, char **error);
void legatum_online_free(LegatumOnline *online);

// Watching a game in which every empire is AI (crates/native/src/observer.rs): a session with no seat and no orders.
// Same thread as the engine calls. Its view is shown by legatum_map_show(map, LEGATUM_CLIENT_OWNER); show it again
// when a snapshot's "map" changes (a new perspective).
typedef struct LegatumObserver LegatumObserver;
// Start from GameSetup JSON with no human seat. NULL on failure, with the reason in *error (free it with
// legatum_engine_free).
LegatumObserver *legatum_observer_new(const char *setup_json, char **error);
// One request ({"m":"step"}, {"m":"play","on":true}, {"m":"perspective","who":2}, ...), answered
// {"ok":true,"v":snapshot} or {"ok":false,"e":message}. Free the answer with legatum_engine_free.
char *legatum_observer_call(LegatumObserver *observer, const char *request);
void legatum_observer_free(LegatumObserver *observer);

// The game's own faces (crates/native/src/fonts.rs): a .woff file's len bytes as the OpenType font it packs, *out_len
// bytes, or NULL when it is not one. Free it with legatum_online_free_bytes. Any thread.
uint8_t *legatum_font_unpack(const uint8_t *woff, size_t len, size_t *out_len);

#endif
