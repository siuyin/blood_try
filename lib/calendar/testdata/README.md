# Calendar layout test data

`reference_feb_2027.png` is the reference layout for **February 2027** that `./cal`
should reproduce (single-month, default B/W mode).

Provenance: captured from the conversation as "Image 2" (the reference), saved here
so the layout can be compared against programmatically / visually. Image 1 (the
current broken output, January 2027) is intentionally NOT committed.

Key reference properties (measured from the PNG, landscape 792x540 PDF at ~1.4x):

- Large bold serif title ("February 2027"), centered near the top (~44 pt).
- Full weekday names as **smaller, regular serif, all black** headers sitting just
  above the grid top line (Times-Roman, ~11 pt). Weekend headers are NOT colored.
- Full rectangular grid with thin black lines occupying most of the page height.
- **Bottom band is an extra full-width row of the grid** (vertical column lines run
  through it). The rightmost two cells each contain a bordered mini-calendar
  (prev month = January 2027, next month = March 2027) with its own title, weekday
  initials and day grid. The left five cells are empty but still gridded.
- Large bold serif day numbers (~22-24 pt), top-left padded in each cell.
- Weekend day numbers gray in default B/W (~0.6 gray), red with `--color`.
- Bottom margin small (~12-15 pt), side margins ~30 pt.

Do not edit this image without updating the layout tests that assert against it.
