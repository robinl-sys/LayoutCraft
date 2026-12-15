# Reading DWG files (R13 to R2018)

Visio can embed an AutoCAD drawing in a page and draws it itself. LayoutCraft reads the embedded drawing and draws its
lines, arcs, circles, light polylines, texts, hatches and block inserts, for R13 to R2018. This note records the current
state and the reader's stages. The stage notes are historical: a later stage can supersede an earlier "refused" or
"skipped" statement, and the current state below is the one to rely on.

## Current state (2026-12-14)

The reader is read-only and is used for a DWG embedded in an OLE object of an imported `.vsdx` (`media.rs`): there is no
"open .dwg" command, and when reading fails the OLE preview picture stays. The work is tracked by issue #297; the stage
notes below are the detailed record.

- **Versions:** R13 (AC1012), R14 (AC1014), R2000 (AC1015), R2004 (AC1018), R2007 (AC1021), R2010 (AC1024), R2013
  (AC1027) and R2018 (AC1032). R12 and older are refused, and a version newer than AC1032 is refused.
- **Containers:** R13-R2000 file header, section locators, class section and object map. R2004+ encrypted 0x6c header,
  page map, section map, masked page headers and R2004 LZ77. R2007 interleaved RS(255,239) system pages, R21 LZ77,
  CRC-64 on the header, maps and pages, and single-symbol RS correction. R2010+ MS/MC object header and pair-encoded
  object type; R2013 adds the DS binary-data bit; R2018 reads the BLL graphic-image size.
- **Drawn:** LINE, ARC, CIRCLE, LWPOLYLINE, 2D/3D POLYLINE with VERTEX/SEQEND, TEXT, MTEXT (plain text), POINT, SOLID,
  TRACE, 3DFACE, ELLIPSE, SPLINE, RAY/XLINE clipped to the box, HATCH (solid; pattern as a light fill; elliptical and
  spline boundaries; gradients), INSERT/MINSERT with blocks and visible ATTRIB, nested inserts to depth 16, layers,
  ACI and true colours, and R2000+ line weights.
- **Header variables:** R13-R2018 are read to CELTSCALE and exposed as `Drawing::header` (SPLINESEGS, LTSCALE, LUNITS,
  LUPREC, TEXTSIZE, THICKNESS, CELTSCALE, FACETRES); no drawing decision uses them yet.
- **Tests:** synthetic writers for each format stage, the specification's R14 vectors, and five private downloaded
  samples (AC1018, AC1021, AC1024, AC1027, AC1032) with entity counts and known texts. Run
  `cargo test -p layoutcraft-vsdx`. All five samples have 15 hatches and none has a gradient flag or a curved boundary
  edge, so those stages are synthetic-only.

## Sources
The public "Open Design Specification for .dwg files" of the Open Design Alliance (chapters 2.6 modular chars, 2.14 checks, 3 R13-R15 file
organisation, 10 class section, 23 object map). Its worked example of an empty R14 file gives the bytes of a file header, which the unit
tests use as a test vector. For chapter 5.10 only, the MIT-licensed ACadSharp reader was read as a cross-check of the copy table; the
implementation follows the specification, and no GPL, LGPL or AGPL source was read (AGENTS rule 15).

## What `layoutcraft_vsdx::dwg` does
- `read_header`: the R13-R2000 file header: version (`AC1012`, `AC1014`, `AC1015`), preview position, code page, the section
  locators, and the check value of the header (a CRC-16 with the reflected polynomial 0xA001, started at 0 and combined with a constant
  that depends on the number of locators, as the specification lists). R2004+ files have their own header readers in `r2004.rs` and
  `r2007.rs`.
- `header_variables_section`, `class_section`: the data of the two framed sections, after the start and end sentinels and the check value
  (started at 0xC0C1, over the size field and the data) were verified. The data is bit-coded and read by the header-variable and class
  readers.
- `object_map`: the table of every object's handle and file position. Measured on a real R14 drawing (22,284 objects):
  - a block is `size (big-endian, counts its own two bytes) | entries | check value (big-endian)`; the check covers the size and the entries
    and starts at 0xC0C1; a block of size 2 ends the map;
  - **every block starts again from handle 0 and position 0** (the wording of the specification can be read as one running total); with
    that reading all positions lie inside the object data, and each object's own length field leads exactly to the next object's start
    (22,283 of 22,283 neighbours);
  - handle steps are unsigned modular numbers; position steps are signed: a set 0x40 bit in the last byte negates.

## Stage 2: bit-level types and the class section
- `BitReader`: bits most significant first, at any bit position: B, BB, 3B, RC, RS, RL, RD, BS, BL, BLL, BD, DD, 2BD/3BD, MS, handle
  references (code, byte count, bytes) and text (bitshort length, bytes). Each form follows the examples in chapter 2 of the specification,
  and the unit tests run those examples (257, 0, 256, 15, 0 for bitshorts; 4,650,033 for the modular short; handle 5.2.05.E7).
- `classes`: the class table of chapter 10.1 (class number, flag, application, C++ and DXF names, entity or object). Checked on a real
  R14 drawing: all 24 classes read with their expected names (LWPOLYLINE, HATCH, OLE2FRAME and so on). Application names carry literal
  quote characters in some files; they are kept as stored.

## Stage 3: objects and the line, arc and circle entities
- `read_envelope`: the start of any object (chapter 20): length, type, handle, extended-data and graphic skipping, the object-data size in
  bits, reactors, and for entities the mode, linetype and links flags, colour, linetype scale and visibility. The check value of the whole
  object is verified. Entities and table objects differ (`builtin_entity` tells them apart; classes above 500 say it with their class).
- `read_primitive`: LINE, ARC and CIRCLE data (3BD points, BD radius and angles, thickness, extrusion).
- Checked on a real R14 drawing with 22,284 objects: every envelope reads, each object's own handle equals the object map's handle
  (22,284 of 22,284), and for all 21,469 lines, arcs and circles the entity data ends exactly where the envelope says the object data ends
  (a constant 16 bits after the size field). The specification's own LINE, ARC and CIRCLE dumps are test vectors.

## Stage 4: lightweight polylines
- `read_light_polyline` (chapter 20.4.85, R13/R14 form): flag, optional width/elevation/thickness/normal, point count, optional bulge and
  width counts, 2RD points, bulges. Its object type is the number of the class named LWPOLYLINE in the class table.
- Checked on the real R14 drawing: all 776 polylines (3,119 points) end exactly at the envelope's data size.

## Stage 5: layers and handle references
- `read_layer` (chapter 20.4.54, R13/R14): name, frozen, locked, colour index. The "on" bit is not used: it reads false in a real file whose layer
  is shown, and the specification says the sign of the colour carries the state.
- `absolute_handle` (chapter 2.13) and `entity_layer`: the handle stream of an R14 entity starts at the end of the object data and holds
  the owner (only in mode 0), the reactors, the extension dictionary (a null handle when absent), then the layer. Checked on the real drawing:
  all 22,245 entities resolve to a layer that is in the layer table.
- The specification's own DEFPOINTS layer dump is a test vector.

## Stage 6: drawing an embedded DWG
- `draw.rs` reads the layers and the LINE, ARC, CIRCLE and LWPOLYLINE entities and turns them into SVG paths fitted into the frame of
  the shape that holds the file. The colour is the entity's index, else its layer's, through the published AutoCAD Color Index
  (1-9 named, 250-255 greys, 10-249 the 24 hues with ten shades each).
- TEXT (20.4.3) and MTEXT (20.4.46) become text in the shape: the height gives the font size, the TEXT alignment codes give the box,
  and the MTEXT attachment point gives its nine anchors. MTEXT's formatting codes become plain text (`\P` a line break, `\U+XXXX` a
  character, the rest left out); the text style's font is not read, so Arial is used.
- HATCH (20.4.75): a solid hatch's boundaries are filled exactly (one even-odd path, so holes work). A pattern hatch is a light fill of
  its colour only: the pattern lines are not drawn. A hatch with an elliptical or spline edge is skipped rather than filled wrongly.
- INSERT (20.4.9) with BLOCK (20.4.6) and the BLOCK HEADER (20.4.52): a block's entities are placed by the insert's insertion point,
  scale and rotation (the base point lands on the insertion point). Entities on layer 0 or with colour "by block" take the insert's
  layer and colour; nested inserts are followed up to 16 deep. A non-uniform scale is approximated for radii and font sizes.
- MINSERT (20.4.10) repeats the block in a grid along the insert's own axes (the spaces turn with it); a grid above 4096 cells is
  skipped rather than filling the page. ATTRIB (20.4.4) instances are drawn as their text; an invisible attribute (flags bit 1) is
  left out. ATTDEF is a block's template, not an instance, and is not drawn.
- POINT is a small cross; SOLID and TRACE are filled polygons (the file's 1-2-4-3 corner order), and 3DFACE is a filled polygon,
  with a repeated fourth corner making a triangle. ELLIPSE is sampled into a polyline; SPLINE is sampled (a rational B-spline with
  de Boor when it has control points and knots, the fit points joined otherwise). RAY/XLINE are clipped to the drawing's box.
  POLYLINE (2D and 3D) collects its VERTEX objects until SEQEND; its bulges are drawn as arcs.
- An OLE object's part may be the DWG itself or a compound file with the DWG in its `Contents` stream. When the reader succeeds, the
  paths and texts replace the OLE preview picture in the shape; when it does not (another version, another kind of object), the
  preview stays.
- Lines are drawn at the R2000+ line weight when the file has one; R13/R14 files do not store a line weight at all and keep the
  1 px hairline. A polyline's bulges become SVG arcs.
- Tests: the specification's R14 TEXT example, a synthetic solid hatch, MTEXT, INSERT, MINSERT, ATTRIB and BLOCK HEADER, a block
  flattened through an insert, a MINSERT grid, constructed entities for the fitting, the path commands and the colour table, and
  synthetic POINT, SOLID, 3DFACE, ELLIPSE, SPLINE, RAY/XLINE and POLYLINE readers. The real AC1018 and AC1021 samples each draw
  40 points, and 15 and 14 solids. Not yet tried on a real `.vsdx` that embeds a DWG (no such fixture here), so the hook in
  `media.rs` is code, not a measurement.

## Stage 7: R2000 (AC1015) and line weights
- R2000 uses the same container as R13/R14 (chapter 3): `read_header` accepts `AC1015` and the section locators, classes and object
  map are read as before.
- The R2000+ common entity data differs: the object size comes before the handle, and after the invisibility flag comes the line
  weight byte (29/28 by layer, 30 by block, 31 default, 0-23 a table index). Layers carry the same index in five bits of their
  `Values` short. The LINE layout also changes (a "Z's are zero" bit and RD/DD points); the thickness is a bit followed optionally
  by a BD. ARC, CIRCLE, LWPOLYLINE and HATCH keep their layouts and are read as before.
- The published line weight table (0.00 to 2.11 mm) gives the width at 96 dpi. By-layer takes the layer's value, by-block the
  insert's, and the default is 0.25 mm. R13/R14 has no line weight: those drawings keep the 1 px hairline.
- The R2000+ TEXT and ATTRIB read their DataFlags (which optional fields are present) and RD fields; INSERT and MINSERT read the
  four scale variants; MTEXT keeps the same fields before its handle stream (the R2000+ linespacing fields after it are not needed
  for drawing). R2004 and later are still refused.
- Tests: a synthetic R2000 entity with its line weight and LINE points, and the width/index mapping. There is no real R2000 file in
  this tree, so the R2000 header/object-map path is code, not a measurement.

## Stage 8: R2004 (AC1018)
- `r2004.rs` reads the R2004 file header (the 0x6c encrypted bytes at 0x80, XOR'ed with the published linear-congruential
  mask), the section page map, the section map, and the pages of each data section: the masked 32-byte page header, the page
  checksum, the R2004 LZ77 decompression and the section names.
- The objects come from `AcDb:AcDbObjects` with the map in `AcDb:Handles` (its offsets are relative to the objects section);
  the class table comes from `AcDb:Classes`. R2004+ common entity data adds the XDic missing flag and the ENC colour form
  (ACI, complex RGB or by-layer/block), and layers carry their CMC colour. The entity layouts otherwise follow the R2000+
  forms; the map and object loop are shared with the R13-R2000 path.
- R2004+ HATCH reads its gradient prefix (the flag, angle, tint, colour stops and gradient name) before the common hatch
  data. A two-colour `LINEAR` gradient draws as a gradient (stage 17); the other gradient forms keep a solid fill of their
  first colour. Elliptical and spline boundary edges are sampled (stage 16). R2007 is read in the next stages; R2010 and
  later are still refused.
- Tests: the container (header mask/fields, decompression, page map with a gap, masked page header) and synthetic R2004
  entity/layer objects (the XDic flag, ENC true colour and CMC layer colour).
- Measured on a real AC1018 file from another product (private validation material, not committed): the 1,014 object map
  entries and all 51 classes read, and the drawing gives 96 lines, 8 circles, 33 texts, 36 multi-line texts, 21 layers
  (the off and frozen ones hidden), 5 blocks and 105 drawn paths. The file corrected two parts of this stage:
  - **LZ77:** the first opcode above 0x11 is itself a literal run; the low-bit counts are masked before the offset bits,
    and the two-byte offset forms add their bias (0x4000 or 1); the earlier reading of 0x10/0x20 as long forms was wrong.
  - **Classes:** the R2004 section adds its sentinels and size, a preamble (maximum class number, two zero bytes and a
    bit) and five bitlongs per record. `classes_r2004` reads that layout; the earlier code fed the framed section to the
    R13-R15 reader and returned no classes.

## Stage 9: R2007 meta data (AC1021)
- `r2007.rs` reads the 0x3D8 bytes at 0x80 as three interleaved Reed-Solomon (255, 239) codewords and takes the 239 systematic
  data bytes of each. This works on an intact file; correcting a damaged codeword is a later stage.
- From those bytes it reads the compressed-header descriptor (CRC, key, compressed CRC, ComprLen, Length2) and the compressed
  header.
- Tests: a synthetic interleaved header (systematic data plus parity markers), and short or wrong files refused.

## Stage 10: the R21 decompressor
- `decompress_r21` (chapter 5.10) expands the compressed header to its 0x110 bytes. It is an LZ77 stream: a literal run,
  then a back-reference, then again. Literals are stored in 32-byte chunks whose four 8-byte blocks are reversed, and a
  remainder of 1 to 31 bytes uses the specification's copy table; a back-reference copies forward from the output, so an
  overlapping match repeats bytes.
- `Header::decompress` returns the file-header data; its first words are the header size (0x70) and the file size
  (chapter 5.2). The compressed header's CRC-64 and the header data's CRC-64 (with the check field zeroed) are checked
  with chapter 5.12's normal form.
- One damaged symbol in each RS codeword is corrected: the syndromes of the 16 (or 4) parity symbols locate a single
  error, and a codeword with more than one is refused. The real file's header and a section page are corrected after a
  deliberately flipped byte.
- Tests: the stored order of a literal run, the one- and two-byte back-reference forms, cut-short and overlong blocks
  refused, and a real AC1021 file written by another product (private validation material, not committed): its header
  decompresses to 0x110 bytes whose stored header size is 0x70 and whose stored file size equals the file's length.

## Stage 11: the R2007 page and section maps
- `r2007::load` reads the decompressed metadata (chapter 5.2) and the page map at `0x480 + PagesMapOffset`: a run of
  `size | id` pairs whose addresses accumulate from the data start; a negative id is indexed by its absolute value.
  Both maps are system pages: RS(255, 239) codewords with the metadata's correction factor, then R21 (chapters 5.13
  and 5.10).
- The section map (the page named by `SectionsMapId`) lists each section's name, total size, maximum page size,
  encryption/hash and encoding, then its pages. Encoding 4 stores each page as RS(255, 251) codewords; a page whose
  compressed and decompressed sizes differ is R21-compressed; a gap in a section's page offsets becomes a zero page.
- The page map, the section map and every section page are checked with their stored 64-bit CRC (chapter 5.12), the
  maps with the mirrored form and `UpdateSeed1(0, length)`; a changed page is refused.
- `Package::section_bytes` decodes a section by name. `load` returns the metadata, the page records and the sections.
- Tests: synthetic system-page RS data with a partial last codeword, page records (addresses, negative ids, refused
  negative sizes, overruns and partial records), a section map with a name and a gap page, and a synthetic system page
  (RS then R21). On the real AC1021 file the 37 page records and all 12 named sections read, the decoded
  `AcDb:Handles`, `AcDb:AcDbObjects`, `AcDb:AppInfo` and `AcDb:SummaryInfo` bytes are pinned by length and hash, and the
  handles section passes the shared object-map block check with 925 entries whose offsets lie inside
  `AcDb:AcDbObjects`.

## Stage 12: R2007 objects and entities
- The object map, object data and class table come from `AcDb:Handles`, `AcDb:AcDbObjects` and `AcDb:Classes`; the
  object map uses the same block map as the earlier versions. On the real file all 925 map entries and object check
  values hold, and every object's offset lies inside `AcDb:AcDbObjects`.
- R2007 moves the strings out of the field order. An object's pre-handle data ends with a string stream: the bit before
  the handle section says whether it is present, the 16 or 31 bits before that give its size, and the strings are TV
  (UTF-16). `ObjectReader` hands out the numeric fields from the main stream (through its `BitReader`) and each string
  from the end stream, so the entity readers are shared with the earlier versions.
- The class section has its records first and its strings in an end stream as well; its records add five bitlongs
  (instance count, writing and maintenance versions, two unknown values). The real file's 50 classes read with their
  names and entity/object kinds.
- R2007 common entity data: R2004+ no longer stores the previous/next link flag; R2007 adds material flags and a shadow
  flags byte before the plotstyle flags. The layer on bit is inverted (bit 1 means off), and the layer's CMC colour is a
  bitlong RGB. ARC, CIRCLE, LINE and TEXT use the one-bit default-or-3BD extrusion form; MTEXT adds a reference
  rectangle height before its text height. MTEXT keeps its fixed type number (0x2C), not a class lookup.
- The real file draws 98 lines, its circles, the single-line text "Hello this is a single line text" and the MTEXT
  "this is a Mtext\nwith multiple lines in it", through the block inserts that place them.
- Synthetic R2004 writers were corrected where this stage proved the format: the R2004+ link flag is absent, the ENC
  colour's RGB is a bitlong, the layer on bit is inverted, and the R2000+ extrusion is the one-bit form.

## Stage 13: R2010 (AC1024) container and objects
- An AC1024 file uses the R2004 encrypted header, page map and section map, so `r2004::load` reads its metadata and
  sections. On the real AC1024 sample: 54 object pages, 923 object map entries, `AcDb:AcDbObjects` 1,589,684 bytes,
  `AcDb:Handles` 2,972, `AcDb:Classes` 6,296 and `AcDb:Header` 869.
- The object header changes: after the size (MS) comes a modular char (MC) with the handle stream's size in bits; the
  size counts from after that field; the object type is a two-bit pair (a byte, a byte plus 0x1F0, or a raw short)
  rather than a bit-short; the early object-data size (RL) is gone and the handle stream starts at the end of the size
  less the MC value. The entity header adds three visual-style flag bits after the plotstyle flags.
- The class section inserts one more bitlong (the high half of the size, or an unknown) before the string-stream offset;
  `classes_r2010` reads it. The strings are the R2007 UTF-16 end stream.
- On the real AC1024 sample: 50 classes and 237 entities (96 lines, 8 circles, 33 texts, 36 multi-line texts, 40
  points, 15 solids), 204 drawn paths; its known texts draw.
- Tests: the private AC1024 container, classes and drawing; `is_r2004_plus` covers AC1018, AC1024, AC1027 and AC1032
  for the header and maps.

## Stage 14: R2013 (AC1027) objects
- R2013 keeps the R2004 header and maps and the R2010 object header, and adds one bit after the XDic flag for an attached
  DS binary-data block; `read_envelope` reads that bit. The class section has the same extra bitlong as AC1024 (the
  AC1027 sample carries it even though its maintenance byte reads 0).
- On the real AC1027 sample: 50 classes and 235 entities (96 lines, 8 circles, 33 texts, 36 multi-line texts, 40
  points, 15 solids), 202 drawn paths; its known texts draw.
- Tests: the private AC1027 container, classes and drawing.

## Stage 15: R2018 (AC1032) objects
- R2018 keeps the R2004 header/maps, the R2010+ object header (MS/MC, pair-encoded type, visual-style flags) and the R2013
  DS binary-data bit. From R2010 the graphic-image size is a BLL rather than an RL; `read_envelope` now reads it as such.
  The class section carries the same extra bitlong.
- On the real AC1032 sample: 50 classes and 234 entities (96 lines, 8 circles, 32 texts, 36 multi-line texts, 40
  points, 15 solids), 202 drawn paths; its known texts draw.
- Tests: the private AC1032 container, classes and drawing. AC1032 is the newest version in the samples; a newer version
  is still refused.

## Stage 16: elliptical and spline hatch boundaries
- HATCH edge types 3 (elliptical arc) and 4 (spline) are no longer skipped. The ellipse is sampled from its centre,
  major-axis endpoint, ratio and parameter range; the spline from its degree, knots, control points and optional weights,
  with the same de Boor evaluation as a SPLINE entity. Each sampled edge is joined to the previous edge as a curve
  segment, so the whole boundary fills as one path.
- Tests: a synthetic R14 hatch with a full elliptical edge (65 samples: the first on the major axis, the quarter on the
  minor axis) and one with a quadratic spline (65 samples, through its middle); each draws one filled path.
- The five private downloaded samples (AC1018 through AC1032) have 15 hatches each and none uses an elliptical or spline
  boundary, so the real-file checks do not cover this stage.

## Stage 17: HATCH gradients
- Field meanings follow the ODA specification 20.4.75 and the Autodesk DXF Reference's HATCH group codes 450-470; the
  gradient angle there is in radians, unlike the degrees of a hatch pattern angle (group 50).
- The R2004+ gradient prefix is read in full (angle, shift, one-colour flag, tint, colour stops and name), but only used
  when the gradient flag is on: AutoCAD leaves gradient settings in hatches that are not gradients. A gradient with two
  or more stored stops — a two-colour gradient, or a one-colour gradient whose evaluated endpoint AutoCAD stored —
  becomes a model gradient with the stops sorted and clamped to 0..1. The file's angle is in radians in the drawing's
  y-up coordinates, so it is negated for the model's y-down screen angle.
- The nine presets map to the closest model form. `LINEAR` and `CURVED` are linear gradients along the angle (the curved
  ramp is approximated by the linear one). `CYLINDER`/`INVCYLINDER` run from the first colour through the other at
  mid-way and back to the first. `SPHERICAL`/`INVSPHERICAL` are centred radial gradients.
  `HEMISPHERICAL`/`INVHEMISPHERICAL` are radial gradients whose focus is the model's corner or top/bottom edge centre
  nearest the gradient's screen direction. The `INV` names reverse the colours. An unknown preset keeps the solid fill
  of the first colour.
- A one-colour gradient with fewer stored stops gets its missing endpoint by tinting the colour towards white by the
  group 462 value (0.5 when it is not finite). The file does not record whether the dialog's slider was in its tint
  (white) or shade (black) half, so a shade is approximated as a tint.
- The shift field (group 461) stores a blend between two built-in gradient definitions: 0 is unshifted and 1 moves the
  gradient up and to the left. The model has no such pair, so the value is approximated as a translation of the linear
  gradient line and of a radial gradient's focus towards the upper left, in proportion to the value. A hemispherical
  focus is one of the model's seven radial origins, not a continuous direction.
- Tests: synthetic R2004 hatches with two stops, with the flag off and stale settings, with a one-colour gradient that
  has two, one and no stored stops, with each non-linear preset (including the inverted names), and with an unknown
  preset that keeps the solid fallback.
- The five private downloaded samples (AC1018 through AC1032) have 15 hatches each and none has the gradient flag on, so
  the real-file checks do not cover this stage.

## Stage 18: header variables (R13 to R2018)
- The R2004+ `AcDb:Header` section and the R13-R2000 header-variables section are read up to CELTSCALE. The fields
  follow the specification's chapter 9 list in order, with the R13/R14-only fields and the R2004+ undocumented bits and
  longs gated by version. The values are exposed as `Drawing::header`: SPLINESEGS, LTSCALE, LUNITS, LUPREC, TEXTSIZE,
  THICKNESS, CELTSCALE and FACETRES.
- R2007 and later start the section with an RL total size in bits (after an extra 4-byte high half of the section size
  in R2018, or in an R2010/R2013 file whose maintenance version is above 3), and put the four unit names in the section's
  UTF-16 string stream: the text-present flag is the last bit of the RL-sized stream, with the string size in the 16 bits
  before it. R2013 and later read the BLL REQUIREDVERSIONS before the four unit ratios. The handles are after the string
  stream; none of the fields read here is a handle.
- The BLL length is a fixed 3-bit field, not the 1-3 bit 3B form: a zero length takes all three bits. The earlier reader
  used the 1-3 bit form, which misaligned R2010+ graphic-image sizes; the R2013 sample's REQUIREDVERSIONS exposed it.
- On all five real samples (AC1018 through AC1032): SPLINESEGS 8, LTSCALE 1, LUNITS 2, LUPREC 4, TEXTSIZE 0.5,
  FACETRES 0.5 and CELTSCALE 1. The four unit names are "m", "", "", "" and the first unit ratio is the standard
  412148564080.
- No drawing decision uses the values yet: line types and dimensions are not drawn, so LTSCALE and CELTSCALE have
  nothing to scale, and the current layer and colour do not change entities that carry their own.
- Tests: the real AC1018, AC1021, AC1024, AC1027 and AC1032 samples.

## What is not done

### Formats and entry points
- Versions newer than AC1032, and R12 and older.
- There is no "open .dwg" command and no DWG writer; only the embedded-OLE read path exists.
- Paper space (entity mode 1) is left out; it is drawn only when model space has no entities, so that no drawing comes
  out empty (our choice, not measured against Visio or AutoCAD). The five samples have no paper-space entities, so this is
  synthetic-only. Layouts and viewports are not handled.

### Dimensions
- The seven DIMENSION forms are drawn from the anonymous block the file keeps for each: the last handle of the entity, with
  the block's members found by their owner handle (every such block header is named `*D`). The block's definition points
  are left out. Measured on the five samples (11 dimensions each); arrowheads are block
  references.

### Leaders
- A LEADER is drawn as straight segments through its points (a spline leader too). Its arrowhead and annotation link are
  not used; the annotation text is its own entity.

### Line types
- The LTYPE table is read and a pattern with gaps becomes the model's dashed, dotted or dash-dot line, by entity, by layer
  or by block. The dash lengths, the LTSCALE and CELTSCALE factors and shapes in a line type are not used.

### Block references
- The block of an INSERT is the first of its handles (after the owner) that is a block header; its position differs between
  versions. Block members are found by their owner handle, else by the block's name. A drawing expands to at most 200,000
  entities.
- Block headers are read in the R13, R2000, R2004 and R2007 layouts; all 27 of each sample read with sane base points.

### Entities and tables not drawn
- MLEADER, TOLERANCE, IMAGE, WIPEOUT, MLINE, ATTDEF, VIEWPORT, XREF, 3DSOLID/REGION/BODY/MESH,
  TABLE and other class entities.
- Plot styles, entity transparency, the line type scale and the exact dash lengths, and
  text styles and fonts (TEXT/MTEXT use Arial).
- Pattern hatch lines: a pattern hatch is a light fill of its colour only.
- The header variables are read but not used, because line types and dimensions are not drawn.

### Approximations and unmeasured links
- Gradients: one-colour tints are blended towards white (the file does not record tint versus shade); CURVED is drawn as
  a linear ramp; CYLINDER is a symmetric three-stop linear ramp; HEMISPHERICAL focuses on one of the model's seven
  radial origins; the shift field is approximated as a translation of the gradient line or focus. The exact profiles and
  the two built-in shift definitions are not reproduced.
- No real gradient or curved-boundary sample exists in the tree; those stages are synthetic-only.
- No private `.vsdx` fixture embeds a DWG, so the `media.rs` hook that replaces the OLE preview with drawn paths has
  never been measured against Visio. The drawn embedded DWG has not been compared with Visio or AutoCAD.
- The five real samples come from one source (ACadSharp); no drawings from other writers, and no damaged-file coverage
  beyond the deliberate CRC and RS corruption tests.
- There is no picture of the whole DWG when an object cannot be read; AC1021 files keep the OLE preview in that case.

### Suggested next steps
1. Make a private `.vsdx` with an embedded DWG, open it in Visio and in LayoutCraft, and measure the `media.rs` hook.
2. Compare the five samples' drawn output with Visio/AutoCAD renders (shape bounds, text placement, colours, line widths)
   and add a visual or SVG-hash regression once a reference exists.
3. Get real files with gradient hatches, curved hatch boundaries, pattern hatches, dimensions/leaders, images/wipeouts and
   line types, and gate the tests on `private_fixtures`.
4. Implement the missing entities and tables in the order the samples need them; line types and text styles first, then
   dimensions/leaders, then images/wipeouts and paper space.
5. Use the header variables once line types exist (LTSCALE/CELTSCALE) and decide whether the current layer/colour matter
   for the entity default cases.
6. Refine the gradient approximations against a reference; the shift and one-colour tint are the largest known visual
   differences.
