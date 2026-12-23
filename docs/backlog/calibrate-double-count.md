# `calibrate` can count a sample twice

2026-12-23

In `examples/calibrate.rs` a bucket's upper edge is `lo + 0.1`, which in `f32`
is above the next bucket's lower edge at 0.7 and 0.9. Found by reading the code,
not reproduced.
