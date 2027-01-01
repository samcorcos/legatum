## 2027-01-01: The second of two quick clicks can land on the panel that the first one opened

- **Cause:** a click on a city opens its panel at once, and the panel can open under the pointer. The map then never hears the second click, and the panel's button does. Tests that send both clicks to the map element don't show this. A trial in a real browser did, with a city near the edge of the open map (#4798).
- **Change:** `MapCanvas.tsx` listens on the window for a press that is the second of a double click, wherever it lands, and keeps it from the panel (`overPanel`).
- **How to apply:** try any gesture of two clicks in a real browser on a place whose first click opens something.
