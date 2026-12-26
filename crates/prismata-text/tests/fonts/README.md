# The tests' faces

Subsets of two Noto faces, from the Android 17 emulator's system image
(`/system/fonts`), made with `hb-subset` 15.2.0.

| File | From | SHA-256 of the whole face | Holds |
|---|---|---|---|
| `NotoNaskhArabic-subset.ttf` | `NotoNaskhArabic-Regular.ttf` 1.08 | `4a23dc5dea7f846fb274f7ebb256d25063bc432e2cb810fc9eeb964a3d7ae217` | Arabic's letters, marks and figures, and ASCII's |
| `NotoSansCJKjp-subset.otf` | `NotoSansCJK-Regular.ttc` 2.004, face 0 | `3e7e5afaac2c6d872592d76abedac03a51c6f0fc42d11e311ff2816a6c368afe` | The letters of the sample sentences |

They are here so that every machine sets Arabic and Japanese alike. No package
holds them. Their licence is `Noto-LICENSE.txt`.
