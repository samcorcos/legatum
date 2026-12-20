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

#endif
