#!/bin/zsh
# E1 for each candidate: cargo check on every target of the commit workflow.
source ~/.cargo/env
cd "$(dirname "$0")"
out=../../target/s05/${S05_TARGETS_OUT:-targets.tsv}
: > $out
for p in ${=S05_PROBES:-s05-cpu s05-vello s05-gpu s05-pair s05-skia}; do
  for t in aarch64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim aarch64-apple-tvos aarch64-apple-tvos-sim aarch64-linux-android x86_64-linux-android x86_64-pc-windows-msvc aarch64-pc-windows-msvc x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu; do
    log=../../target/s05/check-$p-$t.log
    start=$(date +%s)
    if cargo check --locked -p $p --target $t > $log 2>&1; then r=ok; else r=FAIL; fi
    echo -e "$p\t$t\t$r\t$(( $(date +%s) - start ))s" >> $out
  done
done
echo done >> $out
