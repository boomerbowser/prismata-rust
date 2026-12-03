# Draft: comment on linebender/vello#2036

**Status:** drafted 3 December 2026 under the Q-S05-1 ruling
(`../requirements.md`). **Not posted.** It is posted, as written or as amended,
only on Meridian's word, from Meridian's GitHub account.

**Why a comment and not an issue.** The issue asking for this setting already
exists ([#2036](https://github.com/linebender/vello/issues/2036), opened
29 October 2026). A maintainer agreed to a `RenderSettings` parameter on
3 November; the author offered a pull request on 5 November; none was open on
3 December. A second issue would duplicate it. The comment adds independent
measurements and one request the thread does not yet make: that `vello_gpu`
take the same setting.

---

## The comment

Another data point in favour of this, from evaluating the sparse-strip
renderers for UI text.

We measured `vello_cpu` 0.4.0 and `vello_gpu` 0.4.0 against exact-area
coverage of the same unhinted outlines (256 samples per pixel, non-zero),
in Latin, Arabic and CJK, set at 12 and 16 px and drawn at 100–200% scale. Ink and
softness are right: total coverage is within 1.3% of the reference and partly
covered pixels within 3%, so there is no blur or thinning. What differs is
where the edges fall: a mean difference of 6.5–10.5 levels of 255, with up to
8% of inked pixels more than 32 levels off.

When the reference itself is flattened at 0.25 px, `vello_cpu` drops to a mean
of 1.1–3.3 levels with at most 1.5% of pixels more than 32 off, and a
calibration sheet of rectangles and discs at fractional positions drops from a
mean of 2.95 to 0.21. So, as the issue says, at text sizes the flattening
tolerance is nearly all of the remaining error.

One request for the design: `vello_gpu` builds its strips with
`vello_common` too, and its output was identical to `vello_cpu`'s in our runs
(Metal, lavapipe, llvmpipe on GL 4.5 and on GLES 3.0). It would help if the
setting reached `vello_gpu`'s render settings as well, so a caller using both
(GPU where there is one, CPU as the fallback) gets the same edges from each.
