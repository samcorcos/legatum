# A `private` Swift type still clashes with a same-named type in the module

2026-12-21, PR #2348.

`NativeUploads.swift` declared `private final class Answer`, and `NativeSnapshot.swift` already had
`struct Answer<Value: Decodable>`. Swift rejects that ("invalid redeclaration of 'Answer'"), even though one of
them is `private`: a file-private type and an internal type with one name in one module collide. The error then
spreads (`Answer()` resolves to the generic one: "generic parameter 'Value' could not be inferred").

The Linux container cannot compile Swift, so the iPhone CI build is the first compile. Before pushing Swift, list
every top-level type name, `private` ones included, across all of `Sources/LegatumEngine` (and across parallel
branches that will merge), and look for repeats:

```
git grep -hoE "^\s*(private |fileprivate |final )*(struct|enum|class|protocol|typealias) [A-Za-z_]+" \
  -- mobile/ios/App/LegatumEngine/Sources/ | awk '{print $NF}' | sort | uniq -d
```

Give file-local helper types a specific name (`UploadAnswer`, not `Answer`).
