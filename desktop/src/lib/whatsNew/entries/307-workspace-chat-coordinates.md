---
pr: 307
date: 2026-12-28
kind: new
title: Your Code chat coordinates, and its threads do the work
---
A Code chat now works like a project chat in the Claude app. Its Claude reads, plans and answers, but it doesn't edit code itself: for any change it starts a thread, which does the work (on its own branch in a Git workspace) and reports back by itself. A thread's result shows in the chat as one line, and clicking it opens the thread beside the chat. When a thread needs you, for a step to allow, a plan or a question with options, you can answer it right there in the Threads panel. Agents a Code chat sends become threads too, and a workspace now has a memory its chats and threads share, so a new thread knows what earlier ones learned. Turn coordinating off under Settings → Yap Code → "The workspace chat coordinates" to let a Code chat edit by itself again.
