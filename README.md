# A three-colourability certificate for PG(6,4)

This verification-only research candidate proves existence under the correctness, soundness and privacy assumptions of the specified Halo2 implementation. No private input, search routine, proving key or generator is distributed. The constraints are fixed by the public geometry.

Priority claim: subject to the proof-system assumptions above, this is to our knowledge the first determination of χ₄(7). The bounds previously implied by published results were 3 ≤ χ₄(7) ≤ 4, and the asymptotic consequence below improves the leading coefficient of the published bound χ₄(n) ≤ 2n/5+O(1) from 2/5 to 1/3. Released by KΛRMA Research. First public release: 24 December 2026 (UTC), [doi:10.5281/zenodo.25610706](https://doi.org/10.5281/zenodo.25610706). The proof file and the verifier are unchanged since that release.

## Independent check

Use a 64-bit system, Rust 1.88 or later, and Cargo. The package pins dependencies in Cargo.lock. Cargo fetches public crates unless cached. On a prepared installation you can add --offline. From this directory run

```
cargo test --locked --release --lib
cargo run --locked --release --bin verify4 -- pg64.proof --test
```

Require both processes to exit successfully. The second prints `ACCEPT PG(6,4) three-colourability` and `5 negative checks passed`. The tests change, truncate and extend the proof. The verifier recreates all parameters and the verification key locally. The proof is randomized and is not bound to a date or author. A local run of the compiled verifier used under 100 MiB of process memory. Compilation and the coverage test have different requirements.

## Statement

A point is a one-dimensional subspace of the seven-dimensional vector space V over GF(4). A line is a two-dimensional subspace. The claim is that the 5,461 points can be coloured with three available colours, such that every line has at least two colours.

Write GF(4) as GF(2)[a]/(a²+a+1) with digits 0,1,a,1+a. Normalize the highest nonzero digit of every point to 1. Two independent rows in reduced form with pivots i > j represent a line uniquely. For rows x,y its points are x, y, x+y, x+ay, x+(a+1)y. The unit tests confirm that every unordered point pair occurs once and compare the entire set of lines to the cover below.

## Public cover

Fix the subspace U spanned by the lowest two coordinate vectors, independently of any colouring. Each two-dimensional subspace B of V/U has a four-dimensional inverse image in V. The quotient has dimension five, hence 5,797 choices of B. The corresponding local projective spaces have 85 points and 357 lines each.

Every two-dimensional subspace L of V projects to dimension 0, 1 or 2 in V/U. Its image lies in some B, by extending a basis if necessary. Thus every L occurs in a block. Conversely all local lines are lines in V. Repetitions do not affect a conjunction. The circuit identifies each local point with the same global point by equality constraints. This last step is essential to the implication from local checks to one global colouring.

## Arithmetic

The constraint field is the Pasta field Fp. The GF(4) arithmetic above serves only to index points and lines. Private labels are constrained by c(c−1)(c−6)=0 and hence belong to {0,1,6}. For an ordered local line let δ be the sum of the last four labels minus four times the first. If the first label is 0 or 6, equality with the average forces every label to be that extreme. For a first label of 1, the other four must sum to 4, which forces four ones. All differences have absolute value at most 24, so the field does not introduce wraparound zeros. Thus δ vanishes exactly for a monochromatic line.

For each group of three local lines, one private cell z satisfies z δ₁ δ₂ δ₃ = 1. This is possible exactly when none of the three differences vanishes. Fixed row selectors enable the colour and block checks on the intended rows only. There are 1,821 colour rows, including two padded cells, followed by 5,797 block rows. The circuit uses a domain of 8,192 rows. The public tests include all 243 possible five-label words and the exact comparison of all 1,490,853 distinct lines. No symmetry of the private colouring is assumed.

## Consequence

Subject to the proof-system assumptions, the upper bound here and the hyperplane lower bound from [T. S. Tomar, New small values and recursive bounds for colourings of finite projective spaces, Hexagon, Theorem 1.1](https://hexagonmath.org/2612.06318v1) give χ₄(7)=3. See also [Bishnoi, Cames van Batenburg and Ravi, Remark 3 and Lemma 2](https://arxiv.org/pdf/2512.01760v3#page=7). Lemma 2 gives χ₄(n) ≤ χ₄(n−6)+2 for vector dimension n ≥ 8. Writing n = 6m+r with 2 ≤ r ≤ 7 yields χ₄(n) ≤ 2m+χ₄(r), hence n/3+O(1) as an upper bound. No optimality of the asymptotic coefficient is asserted.

[Halo2 project](https://github.com/zcash/halo2)

## Contact

For questions or requests, please write to rkdtn128@gmail.com.
