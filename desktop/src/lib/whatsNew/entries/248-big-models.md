---
pr: 248
date: 2026-12-11
kind: improved
title: Bigger on-device models run far faster
---
A model too big for your graphics card used to be squeezed onto it anyway and crawl. Now llama.cpp places it itself, keeping what doesn't fit in your PC's memory: Qwen4-35B-A3B went from 7 to about 80 tokens (pieces of words) a second on a 16 GB card. Models that fit your card run exactly as before.
