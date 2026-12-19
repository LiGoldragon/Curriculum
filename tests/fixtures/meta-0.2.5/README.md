# Meta 0.2.5 Matrix compatibility fixture

`curriculum.matrix` was written by Curriculum 0.4.24
(`b0f469dc7657837f32f44e32b500b3a6a6cec5d6`), built with `default,text`
and its pinned Meta 0.2.5 (`06500a684715912f0ce6d3c1e6168653f9c10a14`).
It contains no production state or paths. A private pair was started with
an empty state directory and no deployment file, then its own Meta client
sent one request:

```datom
Configure.{ Some.0 FrontMatter.[
  { edition SingleLine AnyValue }
  { visibility SingleLine OneOf.[ start legacy-harness ] }
] }
```

It returned Configured at revision 1. The pair was stopped before copying
the Matrix. The fixture's SHA-256 is
`c6657b1048b3caba7ca28f5250b11801318ae145fe147c2281070531b2a436ee`.
Do not regenerate it with the current writer: the point of this input is
to exercise the older archive.
