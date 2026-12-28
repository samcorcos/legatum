## 2026-12-25: a new canvas in every frame stops the page seconds later

- On the 3D map the picture stood still for a quarter of a second every ten seconds or so while the camera moved. The size in the key of a badge's stored picture wasn't rounded, so every frame of a zoom painted new canvases and threw old ones away. Chrome destroys dropped canvases together, on the page's own thread.
- Round every size, angle or colour that goes into the key of a stored picture. The badge's size now goes in steps of half a pixel.
- To find it: trace with `disabled-by-default-v8.gc` and `disabled-by-default-cppgc`, and look for a long `CppGC.SweepInvokePreFinalizers`. Or count `Document.createElement` per frame: anything well above zero while only the camera moves is suspect.
