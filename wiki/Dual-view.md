# Edit one program in both views

1. Open examples/sum_even.dyh in Studio. The left side contains a function, a loop and a call to print. The right side shows the inferred types.
2. Find `total`. The compiler emits mut because the loop updates it. Compare this with the immutable nums binding.
3. Use Switch to make the projection editable. Save it under a new filename outside the examples directory.
4. Remove ref from the argument to sum_even. Inspect the first diagnostic, then undo the edit.
5. Run the restored source. The output should be 12.

## Verify an agent edit from the command line

```powershell
dyro convert examples/sum_even.dyh -o target/check.dya
dyro check target/check.dya --json
dyro convert target/check.dya -o target/return.dyh
dyro run target/return.dyh
```

The workflow checks that the projected program runs. For exact IR identity see [the automated checks](../tests/quality.rs). Keep a single authoritative source for each module to avoid conflicting edits.
