# The iPhone app rewrites the keys of JSON it sends back (2026-12-23, #2731)

The snapshot decoder uses `convertFromSnakeCase`, and `JSONValue` (a request or item kept to send back as it came) goes through it:
`stop_on_block` comes back as `stopOnBlock`. Serde ignores the unknown key and uses the default, so the request still parses and then
matches nothing: a × that silently does nothing, and headless Rust tests pass because they skip Swift. A request the session hands
out keeps every key to one word, or carries the value as JSON text (`cancel_given` does).
