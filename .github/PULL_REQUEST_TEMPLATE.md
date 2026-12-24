## Summary

<!-- Explain why this change is needed and what it changes. -->

## Checklist

- [ ] No real taxpayer data (SSNs/ITINs, EINs, names, addresses, or real forms) in code, tests, fixtures, or screenshots
- [ ] `cargo xtask verify-landing` passes (or relevant subset documented below)
- [ ] `cargo xtask pii-scan` passes
- [ ] Any tax parameter or line formula cites a primary IRS/state source in `research/sources/*.toml`
- [ ] Shipped TY2025 math crates (`t4a-*-2025`) were not modified without explicit approval
- [ ] UI changes follow [`docs/UI_GUIDELINES.md`](docs/UI_GUIDELINES.md)
