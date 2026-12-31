`beside T3CODE keep [CASES]` asks t3code for every part in `PIECES` except `UNKEPT` and writes case and answer to `beside/kept/PART.txt`, held by CI without t3code; a part added to `PIECES` is kept by the same line.
`keys` is in `UNKEPT`: its made-up strings look like real keys to GitHub's secret guard, so it stays with t3code where t3code lies, and here as made-up cases when the test runs.
When t3code moves on (`beside T3CODE follow`), run `keep` again: the difference of the files in `beside/kept` is the list of what changed there.
