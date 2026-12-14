# XT text interoperability notes

Target the public 12006 part format. Section and page numbers below refer to
the printed pagination of the [April 2008 reference](../SOURCES.md).

* Physical layout (pp. 13–17). Remove record padding and CR/LF before parsing.
  A wrap can even split a number. A numeric delimiter belongs at the start of
  the next line if a wrap would leave it trailing. Read counted strings by
  byte length. Flags, signs and the unset marker can touch the next field.
* Logical layout (pp. 4–12). Build an index before resolving links. The single
  part starts at index 1, independent of record order. Index zero is null.
  Distinguish these references from the unique node IDs of entities in a part.
  The terminal pair is 1 0. Unknown layouts require a schema, so fail explicitly.
* Topology (pp. 21–27, 87–99). An outward-oriented solid face belongs to two
  shells. Its front borders void and its back borders material. The body region
  chain begins with the exterior void. A complete sphere needs one face and
  no trimming loops, artificial seams or pole vertices. A loop walks directed
  fins with the face to the left. Each solid edge has two opposite fins. A fin
  references its destination vertex. A closed ring edge can omit both endpoints.
* Precision (pp. 24, 87). Typical size and linear resolution are 1000 and 1e-8.
  An unset vertex or edge tolerance implies half the linear resolution. A
  tolerant edge uses per-fin surface curves. Never coerce it to an accurate edge.
* Schema choice (pp. 11–12, 87–90, 100–102, 116–117). Follow the worked
  12006 stream for the body and pointer block lengths. Its body ends with the
  vertex link and its block has count, next and entries. Later indexed-transmit
  fields described in the node catalogue are absent in that example. This
  interpretation needs independent interoperability testing.
