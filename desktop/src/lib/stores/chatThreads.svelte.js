// The Threads button in the title bar (ControlPanel, while a Code chat shows;
// as the Claude app's Projects have a Threads panel beside the project chat)
// and Chat's panel (ChatView): each press counts (`presses`) and ChatView
// shows the chat's Threads tab, or closes the panel while it shows. Chat
// says whether a Code chat shows (`shown`), whether the tab does (`open`)
// and how many of its threads wait on the person (`waiting`: the dot). A
// thread's result line in the chat (LinkedMessage) asks for its thread
// (`want`: its id), which ChatView opens in the panel. While a thread's
// reply box takes a dictation (its mic), `dictation` is where the words go
// (ChatView hands it `yap-chat-dictation` in place of Chat's own box).
export const chatThreads = $state({ presses: 0, open: false, shown: false, waiting: 0, want: null, dictation: null });
