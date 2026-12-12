---
pr: 258
date: 2026-12-12
kind: fixed
title: Screen recordings keep every screen, and Claude sees them sharp
---
Long or busy screen recordings no longer lose screens that were up for a second or two. Yap used to space frames further apart once a recording passed 60 of them. Now it keeps every change and, when it has to make room, drops the frame most like its neighbours. After a click it waits for the app to answer and keeps looking for a second, so the page a click opened always gets its frame. Frames sent to Claude stay at full size (as JPEG when needed), so small text stays readable instead of being shrunk to half. In a Code chat, Claude is told which picture is which frame file, and when you recorded only a box, that what showed outside it isn't in the recording.
