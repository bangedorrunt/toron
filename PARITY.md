# What toron keeps of t3code, and what only toron has

t3code is held at `1366d26f0a248ee5e8a76fa2f77b53739b2a828f` (December 27, 2026), so that this list has one meaning. Its screens and what
lies under them are split into things that they do. A row is **there** when toron does it and a test stands for it, by its name;
**untested** when no test does; **partly** or **missing**, with what is open; or **left out**, with the reason. Where toron does it in a way of
its own the row says so: that is a difference on purpose, and nobody mends it away. `trials/parity_tests.blood` holds this list against
the tests, so that a row can't lose its test in silence, and the sums against the rows.

`beside T3CODE follow 1366d26f0a248ee5e8a76fa2f77b53739b2a828f HEAD` names every change of t3code's core, and every change in a folder
nobody has judged yet, whether or not its title begins with `feat` or any row names it; it ends with 1 while one of them has no answer, 0
when all are answered, and 2 when it could not look. `PARITY-core.md` beside this file holds the judgement of every folder of t3code's
code (`core`, `rows` or `left out` with the reason); `PARITY-core-answers.md` holds one answer by full commit id (`ask`, `ours` or
`left out`, with the reason). Add `--answered` to see the answered ones too.

Kept: 231. There: 231. Untested: 0. Partly: 0. Missing: 0. Left out: 52.

## The list of threads, and the finder

| It | State | More | In t3code | What stands for it |
| --- | --- | --- | --- | --- |
| One list over all projects and machines | there |  | Sidebar.tsx | “another machine is there once it is reached, and its projects are its own” |
| What needs you first, then what is at work, then the newest | there, its own way | also by newest or by project | sidebar sections Pinned, Active, Working | “the list has what needs you first, then what is at work, then the newest, or goes by time or by project” |
| Kept on top | there | a thread or a whole project | thread.pin | “the list has what needs you first, then what is at work, then the newest, or goes by time or by project” |
| Put off until later | there, its own way | five times to begin with, and yours; what was there when you put it off stays off, and only something new brings it back early. The times are held against t3code by `beside` | CustomSnoozeDialog, SnoozePresetsSettings, threadSettled | “a thread that you put off comes back at its time, or as soon as something new in it needs you”<br>“one that you put off for ever stays off until you wake it”<br>“a time of your own is one that is still to come”<br>“the rows of that menu are yours” |
| Put away by hand and brought back; a new word brings it back | there |  | settle | “a finished thread is seen once you look, put away by hand, and back with something new”<br>“putting away or putting off the thread you read opens the next one, or a new thread” |
| Put away by itself after some days | there | pinned ones stay. Not held against t3code yet | ThreadSettlementService | “a finished thread goes out of the way after as long as you said, unless you brought it back” |
| Put away when its pull request is merged | left out | work lands on main itself | autoSettleOnMerge |  |
| Archive and delete, apart from putting away | left out | toron's record only grows, and one way out of the list is enough | ArchivedThreadsPanel |  |
| Undo in the moments after: put away, later, unpin | there |  | thread.undo, SidebarThreadUndoNotice | “what you just did to a thread can be taken back for a moment, and nobody else's note goes with it”<br>“putting off and taking from the top can be taken back too” |
| Rename a thread | there |  | F2, Rename | “a thread gets the name that you give it, and its first words again when you take that back” |
| Titles written by a model | left out | an extra call for each thread; it goes by your first words | thread.regenerateTitle |  |
| Seen, not seen yet, and mark as not seen | there |  | toggleRead | “a finished thread is seen once you look, put away by hand, and back with something new” |
| Words you began and did not send show in the list | there |  | SidebarDraftBlock | “words that you began and did not send show in the list, and can be let go and had back” |
| Choose several threads and act on all | there |  | threadSelectionStore | “several threads are chosen one by one or all between two, and what you do is done to all of them”<br>“several rows are chosen with a finger, and put away together” |
| Drag into your own order | there, its own way | what needs you says so wherever you put it | Sidebar.drag | “rows go where you drag them, what is new stands above, and what needs you says so wherever it is”<br>“with a mouse the list gets wider at its edge, rows go where they are dragged, and one under the mouse says more” |
| Drop files on a thread in the list | there | it opens, with the files in its field | SidebarFolderDrop | “a file shows how far it is, goes along with what you say, and falls on a thread of the list too” |
| Groups of threads | left out | in t3code they hold together what agents start; here that is one thread with its crew | SidebarThreadGroup |  |
| Threads that run other threads (t3code's captains) | left out | toron has captains of its own; t3code's change to its server is not followed | captainTools, CaptainReplyReactor, CaptainThreadsPanel, CaptainRequests |  |
| By project | there, its own way | a thread that needs you shows also when its project is folded | Boring sidebar | “a project folds away, and a thread in it that needs you shows all the same” |
| Show only one project or some machines | there, its own way | what needs you elsewhere is said | SidebarProjectScopeMenu, SidebarEnvironmentFilter | “one project or one machine alone shows, and what needs you elsewhere is said”<br>“following a thread outside the chosen scope widens it, and the chip clears it” |
| What a row shows | there |  | SidebarRowLayoutRow, resolveThreadStatusPill | “a row shows the parts that you want, and that its captain is at a limit” |
| Details when the mouse rests on a row | there |  | ThreadHoverCard | “the row under the mouse says more about its thread, and its menu opens where it is” |
| The thread's menu from its row, by right click or a long press | there |  | threadActionMenu | “the row under the mouse says more about its thread, and its menu opens where it is”<br>“a row of the list has its menu under the other button of the mouse, or under a finger that stays” |
| Swipe on a phone | there |  | mobile app | “a thread that is drawn aside with a finger shows what can be done with it, and a press beside it closes it” |
| Earlier ones behind a button | there |  | Settled paging | “the oldest threads wait behind a button, but never one that needs you” |
| Make the list narrower, or hide it | there |  | sidebar.toggle, threadSidebarWidth | “the list gets narrower, wider or out of the way, and what needs you is still said” |
| Keys 1 to 9 open a thread, with their numbers shown while you hold the key | there | a digit alone answers a question in toron; the Mac app opens by the same keys and shows no numbers | useThreadJumpHintsVisible | “a number opens the thread that shows it while its key is held”<br>“a link brings words for a new thread, and the numbers of the threads show while the key is held” |
| Next thread and the one before | there |  | thread.next, thread.previous | “a key goes to the next thread of the list and to the one before” |
| Switch between the last ones you looked at | there | the bound shortcut chooses the thread before this one at once (one back with Shift), draws the list only if its modifier stays down 200 ms, commits on release, cancels on blur or an early pointer press, and keeps the thread itself | recentThreadSwitcher | “a shortcut chooses the last thread, its list steps and takes, and letting go commits”<br>“the shifted recent shortcut yields to another command until the recent list is up”<br>“the recent shortcut chooses at once, shows after a delay, and cancels on blur”<br>“a thread that went away while the list was open is not opened”<br>“a quick Ctrl+C leaves this thread, a tap of mod+e switches without the list, and a hold shows it” |
| Back and forward through what you looked at | there |  | navigationHistory | “back and forth go through what you looked at, past what is gone”<br>“the browser's own way back goes through what you looked at, and a key held leads through the last threads” |
| Finder over threads, captains, projects, files and things to do | there |  | CommandPalette | “the finder goes where it says, does what it says, and only then” |
| Finding words inside threads | there | picking a message match opens that thread with its words already in that thread's find; both ways to find are held against t3code by `beside` | threadSearch | “messages are found by all of the words in them, whole ones first, and in quotes by the words together”<br>“words are found inside threads, and a slash offers what can be done from there” |
| The finder does what the menus do | there |  | CommandPaletteThreadActions, CommandPaletteSettingsItems | “the finder has everything that the menus and the settings do” |
| New thread, to any captain of any project | there |  | chat.new | “what you start goes to the captain, opens, and shows at the side” |
| Send and begin another at once, or go to the next thread | there |  | composer.sendBackground, sendAndNextThread | “you send and stay, send and go on to the next thread, or send and begin another” |
| A thread without a project | left out | agents work on a project's one shared code | No project |  |
| The same words to several models at once | left out | both would land on the same main; a captain asks two models for a hard choice | useMultipleModelSend |  |
| Side chats and forks | left out | a captain is free to talk while its crew works, and keeps one line of work | useSideChat, /fork |  |
| Copy a link to a thread, and paste it as one | there |  | thread.copyReference | “a link leads to a thread, and pasted into words it says which thread that is” |
| How many need you, on the tab and the icon | there |  | badge | “a workflow that is stuck and a project in which nothing goes on call you, and count” |

## The thread

| It | State | More | In t3code | What stands for it |
| --- | --- | --- | --- | --- |
| You, the captain, the crew and what came out, in the order of time | there, its own way |  | MessagesTimeline | “what you start goes to the captain, opens, and shows at the side” |
| Words come in as they are written | there, its own way | each paragraph once it is whole, or only when all is there, as you choose; which part shows when is held against t3code by `written` in `beside`. With Claude Code from 2.1.152 on. What a captain gives as its answer to an ask is one receipt and comes whole | responseStreaming | “an agent's words show while it writes them, each paragraph once it is whole”<br>“who likes it better sees what an agent wrote when that is whole”<br>“however an agent's words are cut into parts, in the end each stands there once and whole”<br>“an older Claude Code is not told of the moment that it does not know, and a newer one hands over what it writes” |
| Its steps, folded, open or left out | there | also only what failed, and only your words and the answers | toolCallVisibility | “you choose which steps show: all, those that failed, none, or nothing but your words and the answers” |
| Steps in groups that say what they came to | there |  | TimelineWorkGroupRows | “many steps in a row are one line that says what they came to, and opens”<br>“what steps came to names the two kinds that matter most, and counts a file once” |
| A step opens to its command, its output and how long it took | there | its output resizes by drag or keys, keeps the height, and colors ANSI in light and dark while following its end | TimelineWorkEntryRow, CommandOutputPanel | “a step that runs says what it said so far, and one that failed says so”<br>“what a command says is heard while it runs, by its own tool and nobody else's, and is gone when it is over”<br>“an opened step's output has a separator you can drag, resize with keys and reset”<br>“command output colors ANSI spans and keeps no escape bytes” |
| From an edit straight to the change it made | there |  | Open diff | “from a step that changed a file it is one press to what changed in it” |
| What it thinks | there |  |  | “what an agent thinks shows where you want it, and how full its memory is” |
| Its own list of steps, beside the thread | there, its own way | what is to be done is work of the crew, each part with who is at it and how it stands, planned first when you want that | ThreadDetailsTasks | “a plan waits for you, and can lose a part before it starts” |
| Questions with choices, by press, by digit or in your own words, also with files | there | when several questions wait in one thread, each says which of how many it is and a pick moves the digit key to the next | ComposerPendingUserInputPanel | “a digit answers what needs you here, and only once you can have read it”<br>“your own words answer what was asked last, or go to the captain while it works, or go on after it”<br>“when several questions wait in one thread, each says which of how many it is and a pick moves the digit key to the next” |
| Several questions in one card | left out | each question is an ask of its own here, so each can wait or be answered alone | ComposerPendingUserInputPanel |  |
| Your yes before something happens | there, its own way | the plan first, and a look before main, in place of a yes to each command | TimelinePendingApprovalRow | “a plan waits for you, and can lose a part before it starts”<br>“a plan waits for your word, and a change for your look”<br>“look first: what is green waits for you, goes back with your words, and lands when you say so” |
| The plan as parts you can leave out | there | its parts can be copied and downloaded as Markdown | ProposedPlanCard | “a plan waits for you, and can lose a part before it starts”<br>“a plan can be copied and downloaded as Markdown” |
| Who works on it, live, and one of them beside the thread | there |  | ThreadSubagentsPanel | “the crew comes, asks you once, lands all of it, and the captain says so” |
| Stop all, stop one, let go on | there |  | thread.stop | “SC-5 you take work away from its holder, and another gets it”<br>“Stop all, stop one, and let one go on” |
| Go back to an earlier message and change it | left out | toron's record only grows; landed work is taken out again as new work | useTimelineRewind |  |
| Find inside this thread | there | selected words start find, and mod+g / mod+shift+g step matches from anywhere | chat.find | “words are found in a thread where they stand, and you go from one to the next and round”<br>“words are found in a thread, what is marked is quoted with a remark, and your messages lead to where they stand”<br>“selected words start find and mod+g steps matches from anywhere” |
| Jump from one of your messages to the next, with a small map | there | the edge map has previous and next turn buttons, arrow keys, and the words of what came of a turn when the mouse rests on a stroke | thread.previousTurn, TimelineMinimap | “each of your messages has a stroke at the edge that leads there, and every message its time”<br>“words are found in a thread, what is marked is quoted with a remark, and your messages lead to where they stand”<br>“the edge map has previous and next turn buttons and shows what came of each turn” |
| Where the page stands | there | held PageUp/PageDown page through the thread, and Home reaches its oldest message | useTimelineFollow, useTimelinePositionRestore | “a thread opens where you left it, and a button leads to its end”<br>“what the app goes to comes into sight, there is a way to the end, and your messages lead there”<br>“Home reaches the oldest of the thread” |
| When something was said | there |  | formatChatTimestampTooltip | “each of your messages has a stroke at the edge that leads there, and every message its time” |
| Copy an answer or a piece of code | there |  | MessageCopyButton | “an answer and a piece of code are copied as they stand” |
| Copy your own message | there | a tall own message folds, its files show as download chips, and a steer waiting to be read is marked | TimelineUserMessageRow | “your own words are copied as you wrote them, and an answer as it was written”<br>“a tall own message folds, its files show as download chips, and a steer waiting to be read is marked” |
| Quote an answer or what you marked in it | there |  | AssistantSelectionToolbar, citations | “what you quote goes with what you say to it, and leads back to where it stands”<br>“a quote can be taken out again, stays in this browser, and a key in it stays out”<br>“words are found in a thread, what is marked is quoted with a remark, and your messages lead to where they stand”<br>“words marked in a small page of an answer are quoted” |
| Read an answer aloud | there | with a voice of the device itself, so that nothing goes to anybody | ReadAloudBar | “an answer is read aloud, stops for a moment, goes faster, and ends by the same button or by itself”<br>“an answer is read a sentence at a time, without its code, and stops when you say so” |
| Voices from a service, or from large models on your machine | left out | costs money, or needs a big download | ReadAloudSettingsSection |  |
| What it changed, file by file with counts | there |  | ChangedFiles | “a patch reads as its files” |
| What there is to know beside a thread | there |  | ThreadDetailsCard | “beside a thread stands what you chose, and nothing at all when you chose nothing” |
| How full its memory is | there | the memory bar turns amber at 80 percent and red at 90 percent | Context window | “what an agent thinks shows where you want it, and how full its memory is”<br>“the memory bar turns amber at 80 percent and red at 90 percent” |
| At a limit: who waits, until when, who takes over | there, its own way | goes on by itself, with a model you named; a limit banner counts down and offers Resume now, Resume at reset / Cancel auto-resume and Snooze until reset / Wake now. Cancel auto-resume holds only this seat and this limit (`Cap` to `HELD` with its numeric reset kept in `Seat.reset`), not the project's setting; "Resume at reset" gives that seat its own reset back and the daemon wakes it; Snooze uses the thread's own "later" note, so a new need brings it back early | UsageLimitRecoveryBanner | “a stand-in goes on for a crew that is at its limit, and nobody is stuck”<br>“a stand-in goes on where a limit stopped a model, and only one that you named”<br>“a limit banner holds only this seat, puts the thread off until the reset, and wakes it once” |
| What stands in the way of a project | there |  | ThreadErrorBanner | “when no pane opens, the thread says what is in the way until one does” |
| How long it has been at it, while it works | there |  | AgentElapsed | “each of your messages has a stroke at the edge that leads there, and every message its time” |
| Answers with a drawing, a chart or a small page in them | there, its own way | an agent writes them right into its answer, so every harness can: a diagram, or a small page, which stands behind a wall and reaches no net and nothing of toron | HtmlRenderFrame, McpAppFrame | “a small page in an answer stands behind a wall, once it is said to its end”<br>“the pages in an answer are those that say so, each with its title”<br>“a small page in an answer comes behind a wall, and only to you”<br>“an answer draws: a diagram that can be large, and a small page that works behind its wall” |
| Small apps that a tool of a harness brings along (MCP apps) | left out | the harnesses work in panes of a terminal, and hand on no such thing there | McpAppFrame |  |
| Very long threads | there | the last 20 of your messages with all that came of them; those before come as you near the top; an opened step group is a bounded, named, focusable Tool calls region | virtualized rows | “a long thread draws its last messages, those before when you want them, and all while you look for words”<br>“the start of a long thread comes when you near it, and what you look at stays where it was”<br>“an opened step group is a bounded, named, focusable Tool calls region” |
| Servers that its agents started, with their address | there | what you run by a press, in its own pane. What an agent starts ends with its command | ThreadServersPanel | “a server that runs shows its address, and ends by a press”<br>“what a program that you started listens on is found, and one that listens on nothing has no address” |
| What waits its turn, said at once after all, or taken back | there, its own way | queues longer than three fold behind "Show all N queued", each waiting message says its place to a screen reader; up/down reorder not built (asks' `after` order is fixed in the log and delivery follows it, so a display-only move would lie) | QueuedRunsControl | “words wait their turn when you want that, and may be said at once after all”<br>“a change that waits for the end of a turn says so, and can be had at once”<br>“a queue longer than three folds behind Show all N queued, and each waiting message says its place” |
| Shorten its memory now, or begin a fresh session in the same thread | there |  | /compact, /clear | “an agent's memory is shortened or begun afresh from its thread, and only where it has one”<br>“a memory is shortened once at rest: by its plugin, or for Claude Code as it starts again”<br>“one that has had no turn has nothing to shorten, and one that begins afresh knows its last session no more” |
| A goal it works towards until it is met | left out | an ask only ends when it is on main and its check passes | /goal |  |
| Go on with it on another machine | there, its own way | the whole project moves, with all that is under way | ThreadHandoffDialog | “a project goes to live on another machine with all that it is, and comes back”<br>“a project moves to another machine when you say so, and comes here without one only when you call that lost” |
| A next message suggested by a model | left out | an extra call after each turn | usePromptSuggestion |  |
| A thread in a window of its own | left out | still a trial in t3code; a second tab does it | ThreadPopoutHost |  |

## The message box

| It | State | More | In t3code | What stands for it |
| --- | --- | --- | --- | --- |
| Grows with your words, keeps them for each thread, also after closing | there |  | composerDraftStore | “the thread you were in is there again after the page was closed”<br>“of two windows neither writes over what the other did, however late it hears of that”<br>“what holds a key stays in its window, and there it stays whatever another one writes” |
| Send with Enter, or with Cmd or Ctrl and Enter | there | Enter for one line sends it, and needs the modifier once the prompt has a newline | sendShortcut | “Enter sends, or makes a new line where you want Cmd and Enter for that” |
| While it works: at once or in turn, and the other way by one key | there |  | followUpBehavior | “words wait their turn when you want that, and may be said at once after all” |
| What waits, from the keyboard | there | what you change keeps its place; what began meanwhile is not changed | thread.steerQueuedMessage, editQueuedMessage | “what waits its turn is changed in place, and what began meanwhile is not”<br>“the first that waits is said at once by its key”<br>“what waits its turn is said in other words, and what is taken back lets nothing in before its turn” |
| Put words by and take them back | there | 100, with their files; arrows, Enter, mod+Backspace and Escape in the list | ComposerStashMenu | “what you put by is kept in a list, with its files, and comes back under what you write by then” |
| Bring back what you sent | there |  | composerPromptHistory | “what you sent comes back a step at a time, and goes when you step past the last”<br>“what you sent comes back from an empty field, and the arrows go through long words first” |
| Files: picked, pasted, dropped | there | 20 MB each; PNG and JPEG are scaled to 2000 px by a switch on this device, HEIC is made a JPEG where the browser can read it | ComposerAttachmentStrip | “a file shows how far it is, what you send waits for it, and one that was not taken holds it back”<br>“files stand over the words, a picture as itself, and any of them can be taken out”<br>“a file shows how far it is, goes along with what you say, and falls on a thread of the list too”<br>“lists go on, marks go round, and a file goes along with what is typed”<br>“a file of 20 MB is taken, and one byte more is turned away” |
| A very long paste becomes a file | there |  | long paste | “a very long paste becomes a file, and a short one stays words” |
| Lists, quotes and code while you write | there | marks stay letters in the field, and a preview over it shows how they read | composer rich text | “a new line of a list begins with its mark, and an empty one ends the list”<br>“a line goes in under the one before it and out again”<br>“a mark goes round what is chosen and away again, without the spaces at its edges, and one star is not half of two”<br>“a list goes on by itself, its lines go in and out, and marks go round what is chosen” |
| Name a thread, an agent or a file with @ | there | t3code @ also names environments, which toron does not | composerThreadItems | “an @ names what is picked and leaves you where you were” |
| Name a pull request with # | left out | toron has none of its own | pullRequestComposerTrigger |  |
| Commands with / | there | workflows, things to run and automations too; `$` offers skills and commands, `:skill-name` calls a local skill | ComposerCommandMenu | “words are found inside threads, and a slash offers what can be done from there”<br>“what you wrote down for all your agents is there with a slash, and not among the files of the project”<br>“the skills and commands in your own folder are named, and nothing else in it” |
| Choose the model: search, stars, hidden ones, your own names, accounts | there | catalog refreshed on open while the old list stands, mod+digit takes the n-th shown model, harness switching clears search and says its name; New badges and folded legacy models come from t3code's own manifest (toron shows what each harness lists, and OpenCode's own status gives no per-model unavailable reason), provider keys left out | ProviderModelPicker | “a harness with more than one account shows them where a model is chosen”<br>“a captain is made from what is there, and nothing that costs by the call is chosen for you” |
| How hard it thinks | there |  | TraitsPicker | “a level is offered only where the harness names one, and goes along to the model that has it too” |
| One level more or less by a key | there |  | composer.increaseEffort | “one level more or less thinking by a key, from its own choice on, and never past the ends” |
| Faster at a higher price | left out | costs extra, and the three harnesses do not offer it in their lists | TraitsSpeed |  |
| What agents may do | there, its own way | any command or only the checks, for each project | ComposerPermissionsSection | “only a command that can do nothing but tell is run unasked”<br>“what agents may do is set for each project, and only the checks is held”<br>“a project set to only the checks keeps its agents from running commands” |
| Folder and branch to work in | left out | no folders: one shared code | BranchToolbar |  |
| Which machine takes it | left out | a project lives on one machine, and can move | LoadBalancingSettings |  |
| Which captain gets it | there, its own way |  |  | “the crew is chosen from the message box”<br>“what you start goes to the captain, opens, and shows at the side” |
| A pasted key is kept out of the conversation | there, its own way | all kinds that t3code knows, held against it by `beside`, and also in the middle of other words; four more kinds | pastedSecrets | “a pasted key is known by its shape and called what it is, and a long name that begins like one is none”<br>“something like a key stays out: of what is sent, of this browser, and by name in the words” |
| Collect remarks on several lines and files, and send them as one message | there | each goes to whoever wrote the lines, or waits in the message box until you send it, grouped by file with range labels and quoted diff lines; a refreshed patch moves the waiting remark or drops it when its lines are gone | reviewCommentContext | “you say something about one line or several, at once to who wrote it, or kept for your next words”<br>“a remark that waits leads back to its file, and pressing a line twice lets it go”<br>“waiting remarks are grouped by file with range labels, follow moving lines and drop when they are gone” |
| Dictation | left out | a phone's keyboard has its own | ComposerSpeechButton |  |
| Links that open toron with words filled in | there | a link names a project of yours, and not a repository to clone; a slash offers "Copy prompt link" for what you drafted | promptLinks | “words of a link stand in a new thread and go nowhere, without what you could not see in them”<br>“a link brings words for a new thread, and the numbers of the threads show while the key is held”<br>“words are found inside threads, and a slash offers what can be done from there” |

## The text of messages

| It | State | More | In t3code | What stands for it |
| --- | --- | --- | --- | --- |
| Headings, lists, tables, tasks, links, safe from what agents write | there |  | ChatMarkdown | “marks show how they will read while you type, plain words do not” |
| Code | there | its colors, its language or the name of its file; copied, long lines broken, how it is written, and one line for a shell run beside. `titled` in `beside` holds the names against t3code | MarkdownCodeBlock | “code has its colors, its language or the name of its file, and one line for a shell can be run”<br>“what is in an answer can be used: code copied, broken or run, a table in another form, a file at its line, a picture large” |
| A file named in an answer opens at its line | there | only files that the project has. `linked` in `beside` holds it against t3code | MarkdownFileLink | “a file of the project that an answer names opens at its line, and other words stay words”<br>“what an answer names opens where it is said, once the names of the files are there” |
| Pictures | there | large by a press, nearer with the wheel or two fingers, next and before; films and sound play | ExpandedImageDialog | “a picture can be made large, films and sound play, and a table can be copied”<br>“what is in an answer can be used: code copied, broken or run, a table in another form, a file at its line, a picture large” |
| Tables | there | copied as Markdown, for a sheet, for a document, for a chat, or as a picture. `tables` in `beside` holds the words against t3code | MarkdownTable | “a table goes as it is read there: as Markdown, for a sheet, for a document, for a chat”<br>“what is in an answer can be used: code copied, broken or run, a table in another form, a file at its line, a picture large” |
| Copied text keeps its marks | there | `copied` in `beside` holds it against t3code | MarkdownCopy | “what is copied from an answer is what it was written as” |
| Formulas | there, its own way | off to begin with, as in t3code. toron sets them itself with the browser's own MathML; what it does not know stays as it was written | renderMath | “a formula is drawn, money is not one, and what is not known stays as it was written” |
| Diagrams written as Mermaid | there, its own way | toron draws 14 kinds itself, without a library of some megabytes; the others are a row of their own below | MermaidDiagram | “each kind of diagram is drawn, with all that it says”<br>“a line to a whole group ends at its wall, a line back goes round, and nobody stands on anybody”<br>“whatever leads where, everything is there, and no two boxes meet”<br>“what cannot be read is not drawn, and what an agent writes in it stays words” |
| The rarer Mermaid diagrams: Sankey, radar, treemap, packet, block, C4, requirement, architecture, ZenUML | left out | each is a drawing program of its own, and agents hardly write them; they stay as they are written | MermaidDiagram |  |
| Arabic and Hebrew from right to left | there | `way` in `beside` holds it against t3code | textDirection | “Arabic and Hebrew run from right to left, each part by most of its words” |
| A link to a thread shows its name and how it stands | there |  | MarkdownThreadLink | “what an answer names opens where it is said, once the names of the files are there” |

## Files and changes

| It | State | More | In t3code | What stands for it |
| --- | --- | --- | --- | --- |
| Every change of a thread, piece by piece, file by file | there | right in 19,025 files of 791 real commits; a binary image change shows the picture itself at its diff row, read from git at that commit | DiffPanel | “a patch reads as its files”<br>“what an author says of a change's readers is kept apart from the change”<br>“a picture in a change shows the picture beside the diff row instead of only not text” |
| Below each other or side by side, two sets of colors, long lines, spaces alone, folded | there |  | diffLayout and the like | “a change stands below each other or side by side, without what is spaces alone, open or folded” |
| Colored by language | there |  | pierre diffs | “code in a change and in a file is colored by its language” |
| Changes by branch and before they are committed | left out | there is one shared code, and every change on it is a piece of work | diff sources |  |
| What landed lately in a project, commit by commit | there |  | Commits | “what landed is listed by its days, more of it when you ask, and one is seen whole with a way to its thread”<br>“what landed is listed with its size, the last first, and each can be seen whole”<br>“your files: a picture as it is, words in all of them, and what landed” |
| A remark on a line, to whoever wrote it | there, its own way |  | DiffCommentAnnotation | “words about a line go to who wrote it” |
| A remark on several lines | there | by drawing along the numbers, with Shift, or by marking words | diffTextSelection | “you say something about one line or several, at once to who wrote it, or kept for your next words” |
| Show the lines between two changes | there |  | collapsed context | “the lines between two changes come when you ask for them, before the first and after the last too”<br>“once it is on main the lines between come from the file as that change left it” |
| The files of a change as a tree, tests left out | there | which files are tests is held against t3code’s own rule; each file row carries its git status mark (A, D, R, M) with a name for a screen reader | DiffFileTree, useHideTestFiles | “the files of a change stand by their folders, and tests can be left out”<br>“tests and what they lean on are told from other files by their names”<br>“the files of a change carry git status marks for added, gone, moved and modified” |
| Find inside the changes | there | Blood's `pkg/regex` on ASCII tables, line by line, with match case, whole word and patterns (`{13}`, `{0,40}`, `.*`, `.+`, `[^a]`, `\W`, `\S`, `\B`, Unicode letters), one file or all changes, next/previous and a count; what it cannot read is said as such; octal and control escapes refused, `\b` in a class is backspace | find in diff | “words are found inside the changes when you look there, and in the thread when you look in that”<br>“find in changes honours match case, whole word, a pattern and one-file scope”<br>“all eight mixes of match case, whole word and pattern agree with t3code”<br>“a long line with a catastrophic pattern stays alive” |
| One whole file | there | colored, pages of 500 lines of at most 400 bytes each streamed from git without holding the file whole, off the reactor so other requests answer meanwhile, opens at a line, its path to copy | FilePreviewPanel | “what an answer names opens where it is said, once the names of the files are there”<br>“folders open one by one, a way through folders that hold one thing is one, and a file opens beside the thread”<br>“a large file falls back to pages, with next and earlier through the log”<br>“a last line with no line end, even one single 2 MB line, is shown”<br>“a cut line shows … on itself and Next only goes to a real next line”<br>“two big files of one commit have separate pages and a remembered line count”<br>“a page past the end is refused and cannot overflow”<br>“a binary file over two MB is refused as no text”<br>“a lost connection does not make a small file fall into pages” |
| Look through the project's folders | there | the finder has the names only | FileBrowserPanel | “folders open one by one, a way through folders that hold one thing is one, and a file opens beside the thread” |
| Search in the text of all files | there | arrows and Enter step through result lines in a windowed list, with the query, bad-pattern why and truncation said | projectSearch.toggle | “words are looked for in all files, one question at a time, by their case, whole, or as a pattern”<br>“words are found in the text of all files, with their case or as whole words or as a pattern, each where it stands”<br>“a bad search pattern says why, and no line stands as a hit” |
| Pictures, PDF, tables and Markdown as they look | there | films, sound, diagrams and pages behind a wall too | components/files | “a file shows as it looks when it is more than text, and as it is written when you ask for that”<br>“the cells of a table in text are read whole, whatever stands in them”<br>“a file of the project comes byte for byte, as what it is, and what can't be shown is only kept”<br>“find in a rendered Markdown file shows the count and steps through highlighted ranges”<br>“typing a longer find in a file counts the new words and stays at the first from where you were” |
| Office files, e-books, notebooks, fonts and archives as they look | left out | each needs a reader of its own as big as toron’s page; you can keep a copy and open it with what you have | components/files |  |
| Change a file by hand in the app | left out | what goes to main passes the checks; your editor is one press away | file editing |  |
| Open in your editor | there | five editors | editor.openFavorite | “a file opens in the editor that you chose, and nowhere when you chose none or it is on another machine” |
| The changes come up by themselves when a turn ends | there | t3code opens the running subagents and linked pull requests first, even mid-turn; in toron the crew stands in the thread itself and in its panes, and the Changes tab comes up beside the thread at the end of a turn, only on a wide page, leaving the focus, words and caret in the message box alone | proactivePanelsEnabled | “the changes of a turn that you watch come up when it ends, if you want that and chose nothing else meanwhile”<br>“what changed comes up beside a thread on a desk, and not on a phone” |
| Make the panel beside a thread wider or full | there | closing the panel returns focus to where it came from | rightPanel.toggleMaximized | “what stands beside a thread is as wide as you draw it, or takes the whole page” |
| Take back what landed | there, its own way |  |  | “undo: what landed is taken out again as work of its own, and what landed after it stays”<br>“only what landed can be taken back, and that is work like any other” |

## Settings, look and keys

| It | State | More | In t3code | What stands for it |
| --- | --- | --- | --- | --- |
| Pages with a search over all of them | there, its own way | you can set a thing right in the results, so they are a plain list with a mark and the polite line says what it stands on, not a combobox/listbox | SettingsSidebarNav | “words on every page of the settings stay inside what cuts them off, and lines do not lie on each other”<br>“settings search opens with a key, steps through matches by arrow and Enter, and lights up where it goes”<br>“a press on a page name in settings search opens the page and lights it up”<br>“Enter on a settings search result goes to its setting and signals the highlight”<br>“settings search keys belong to settings and Escape empties before going back” |
| A project's own over all projects, and back again | there | what is set differently on your machines says so, and one press makes it the same | SettingInheritance | “a project's own setting comes before the one for all, and nothing is something to be set to”<br>“what is set differently on one of your machines says so, and is made the same by a press” |
| Light, dark, or as the machine | there |  | colorScheme | “how it looks is as you set it: light or dark, colors, glass, contrast, motion, width, sizes, changes” |
| Colors | there | five sets, others at night, your own, a theme of VS Code as a file, a picture behind | ThemeSettings | “one set of colors by day and another at night, and your own only where you chose them”<br>“a theme that you bring becomes your night or your day, and what is none says why”<br>“a theme of VS Code gives its colors, with remarks and commas as such files have them”<br>“your colors are kept as you chose them, the rest is made from them, and it says which are hard to read” |
| Looking for themes in an open shop of them, and style sheets of your own | left out | a theme comes in as a file; a style sheet would break with each new toron | open-vsx, custom CSS |  |
| Contrast and glass | there |  | glassOpacity | “how it looks is as you set it: light or dark, colors, glass, contrast, motion, width, sizes, changes” |
| Fonts and sizes | there | any font of your device, for the page, for code and for the message box | TypographySettings | “fonts of your own stand before those of the page, for its words, for code and for what you write” |
| Width of a conversation | there |  | chatWidth | “how it looks is as you set it: light or dark, colors, glass, contrast, motion, width, sizes, changes” |
| Less motion | there |  | panelAnimations | “how it looks is as you set it: light or dark, colors, glass, contrast, motion, width, sizes, changes” |
| Your own keys | there | of t3code's 81 commands 28 have nothing to do here | KeybindingsSettings | “every command has a name and at most one key, and no two the same by default but where only one of them can do something”<br>“keys do what they say: another look, what it took, the parts of the page, a window of its own, and what you marked”<br>“a key does what you bound it to, once, and none that is taken away” |
| Keys that hold only somewhere, and a key for a thing to run | there, its own way | a command says by itself where it has something to do, so no conditions are written | when conditions, script.{id}.run | “a key goes to the first command that has something to do there, and what a project has to run can have one” |
| Menus and buttons show their key | there |  | shortcutLabel | “buttons and menus say which key does the same, as that machine writes it” |
| Through all parts of the page without a mouse | there | F6 and Shift+F6 cycle the parts, shut a standing popup first, and put focus back only when the redraw itself drops it | workspace.focusNext, arrows in the list | “it looks as you want it: a theme that you bring, a picture behind it, and every part is reached without a mouse” |
| Read by a screen reader | there | in a browser, on a phone too. The window of the Mac app is not read aloud; the same app in a browser is | ThreadActivityAnnouncer | “what began, needs you or ended is said once, and rings only if you want that”<br>“every page fits a phone and a desk: nothing sticks out, everything has a name and room for a finger” |
| Other languages than English | left out | until you want one | i18n |  |
| 12 or 24 hours | there |  | timestampFormat | “hours are said as you want them, whatever this machine has” |
| Sure before: put away, stop, undo | there |  | confirmations | “you are asked first before what you want to be sure of, and only then” |
| Harnesses: used or not, where, with what words and environment, more accounts, models | there |  | ProviderInstanceDetail | “an account has an environment of its own, and one that nobody named has none”<br>“a version is found however a program puts it” |
| Installs and updates harnesses | left out | it puts things on your machine; versions show | ProviderUpdatesAction |  |
| MCP servers | there | for all projects or for one, tried by a press, with keys by their name | ToolsSettingsPanel | “tools of two servers never go by one name, and every name is one that models take”<br>“a server gets the keys its line names, and no others”<br>“you sign in to an MCP server from the app, agents use it as you, and nobody but toron sees with what” |
| First model and what stands in for it | there |  | fallbackModel | “another model stands in”<br>“a captain is made from what is there, and nothing that costs by the call is chosen for you” |
| Goes on after a limit, keeps the machine awake, starts when you sign in | there |  |  | “an agent goes on when its limit opens, or waits for your word if you want that”<br>“what a sign-in starts is what was asked for, whatever the folder is called” |
| Notices: when needed, also when done, or never | there |  | NotificationSettings | “you are told what is over by the same rule as your phone: not what you ended, and a workflow once”<br>“a phone hears of what is done only if it asked for that, and always of what waits”<br>“you are told of what needs you once, and not again after a restart” |
| When two ask you in the same words, and when what you asked for is done | there |  | ThreadNotificationCoordinator | “what began, needs you or ended is said once, and rings only if you want that” |
| A sound of its own | there | off until you want one | notifications and sound | “what began, needs you or ended is said once, and rings only if you want that” |
| A project's name, color and place | there | t3code picks an icon from a library; in toron a project shows its own initials in a color you choose or one of its own, or a small PNG you made of what you chose, and its place is its folder | ProjectIconPickerDialog | “a project shows its picture, and only one that toron made of what you chose”<br>“a project's name, color and place are its letters, dye and folder, with no icon library” |
| Things to run by a press | there |  | ProjectActionsSettings | “a button for each thing to run, which runs it in a pane beside the thread” |
| Keys kept for a project | there, its own way | blanked out where a command prints them | SecretsSettings | “something like a key stays out: of what is sent, of this browser, and by name in the words”<br>“a kept key is there for commands, and blanked out where one prints it” |
| What is wrong, and how much is stored | there |  | DiagnosticsSettings | “how your machines are: what is wrong on top, what each agent takes, what is stored, and what goes at a press” |
| A newer toron, seen and taken from the app | there |  | UpdateEverythingDialog | “a newer toron is looked for, got and taken back from the page, which shows how far it is” |

## Usage

| It | State | More | In t3code | What stands for it |
| --- | --- | --- | --- | --- |
| What each thread took, and each model | there, its own way | steps and tokens; for each model also what landed and what came back |  | “what a thread took shows” |
| By day, week and month, by model and by project, as a picture | there |  | usage page | “what it took shows by day and by hour, by model, project and thread, in dollars and in tokens”<br>“what it took is read by day and by hour, what a machine keeps is cleared, and a newer toron is at hand”<br>“each machine says how far its usage is, totals warn while scanning, and you can pin machines and keep the window” |
| What you did with an agent outside | left out | toron counts what was done with it | usage of local sessions |  |
| What it would cost at list prices, with your own prices | there | held against t3code by `beside` | Usage cost, Model prices | “what agents took is priced by the public list, by your own price, or by their harness's word, and gathered by the quarter of an hour”<br>“a price of your own is kept for every machine, and what was taken is asked for again once it holds”<br>“twenty public lists are priced as t3code prices them” |
| What the cache saved | there | exact, partial or unavailable, instead of a flat $$0 when the cache-read rate is unpublished or the provider reported the cost | Cache savings | “what it took shows by day and by hour, by model, project and thread, in dollars and in tokens”<br>“cache savings say when they are exact, partial or unavailable” |
| What is left of your subscriptions | there, its own way | the harness is asked with its own sign-in; toron opens no sign-in file or database, keeps only known numbers in memory, never sends them to another machine, and never spends a reset credit. Claude Code by `get_usage`, a short OpenCode server of its own, asked once and ended, Pi says it has none | Usage Limits | “what is left of the owner's subscriptions shows beside a thread, without the harness's other words”<br>“what the message box says near its end, and a window that has passed or is too old does not stand”<br>“a reached machine's page does not ask for or show the owner's subscriptions” |
| Buying back a limit, and a story of your year | left out |  | Reset credits, Wrapped |  |

## Projects, machines, phone, and work by itself

| It | State | More | In t3code | What stands for it |
| --- | --- | --- | --- | --- |
| Add a project: new, a folder, from GitHub or any address, on another machine | there |  | CommandPaletteAddProject | “a new project goes on to its captain, wherever it is”<br>“a name for a folder comes from what was typed or from an address” |
| First page that says what is there and what is not | there |  | Welcome page | “the first page says what is there and what is not, and how a project gets here” |
| Bringing in old conversations of other tools | left out | they stay where they are | conversation import |  |
| Machines: how each stands, several ways to it, its name, newer toron put there | there |  | ConnectionsSettings | “a machine shows how far it is, what stops it, and which way is in use”<br>“a machine that is off is away, and one that turns you down says why” |
| A phone let in by a code, put out again, gone after 30 days | there |  | pairing | “a phone is let in by a code that runs out”<br>“a code opens the door once, for five minutes, and closes it to a guesser”<br>“a code for the camera is the one another reader could read” |
| Laid out for a phone, moved by finger, on the home screen | there | seen in a real browser of a phone's size, not on a real phone | mobile app | “every page fits a phone and a desk: nothing sticks out, everything has a name and room for a finger” |
| Rings when the app is closed | there |  | push | “a phone is rung only through its maker” |
| What you say while the way is gone | there |  | offline queue | “what you say while toron is away stays in sight, and goes by itself in the order you said it”<br>“what you say while toron is frozen stays in sight, and gets there once and in order when it goes on” |
| Guests by a link | left out | for one person | guest links |  |
| Automations: days, intervals, once, cron, places, one thread or new, plan first, made up for, history | there | the same times as t3code on 240,000 random days, but for the hour that clocks leave out in spring | ScheduledTasksSettings | “an automation is made, started by hand, paused, changed and deleted”<br>“through a whole year every day has its run, and no time has two”<br>“no more in a day than you want, and what was missed only if you want it” |
| Started from outside by an address | left out | needs a public address; toron asks GitHub itself | webhooks |  |
| A run that found nothing puts itself away | there, its own way | it leaves its thread as it was instead of putting it away; and one that keeps failing stops and asks you | Quiet runs | “an automation that found nothing is out of the way at once, and leaves what it told you before as it was”<br>“an automation that found nothing is no news, and one that failed, landed something or asked you is”<br>“an automation that keeps failing stops and asks you once, and goes on when you say so” |
| Workflows | there, its own way | in Markdown, with your yes and waits | workflows | “a workflow is written, run and followed in its thread”<br>“a workflow: a word of its captain, a script, your say, and what each came to goes on to the next” |
| A terminal of your own, a browser, phones to try on | left out | Rex is your terminal; browser and phones were left out on December 23 | ThreadTerminalDrawer, preview, device |  |
| Sends its makers how it is used | left out | toron sends nothing anywhere | TelemetrySettings |  |
| Pages for pull requests and issues | left out | later, if you want them | components/pullRequest, issue |  |
| An app for the Mac | there, its own way | without a browser in it | desktop | “the sidebar and the page stand side by side with a gap, and their tops and bottoms are in line”<br>“in the smallest window there is nothing to press or read that cannot be reached, however long the lists” |

## Words and state on their way

| It | State | More | In t3code | What stands for it |
| --- | --- | --- | --- | --- |
| What happened is written down before anybody is told | there | one log that only grows, each line with its sum | EventSink, OrchestrationEventStore | “power loss at every write and sync keeps every acknowledged commit” |
| One place decides, one after the other, and does nothing outside while it decides | there |  | Orchestrator, EffectWorker | “long random runs” |
| A word that is sent twice counts once | there |  | CommandReceiptStore | “what is said again under the same name counts once, also over a restart” |
| A page goes on where its line broke off, and from a snapshot when it knows too little or too much | there |  | replay cursor, eventLogId | “the feed goes on where it broke off”<br>“a machine's logs go on where each of them stopped” |
| What a page has worked out is held against what the engine has | there, its own way | t3code sends worked-out rows, so its pages work nothing out | shell and thread projections | “a page that came to another world than the daemon goes by the daemon's” |
| A newer program, an older page: the page loads again, once | there |  | server version handshake | “a page goes only when the app it is from is another one”<br>“a page knows when the app is another program by now, and the daemon says what its own world is” |
| Words that another version does not know do no harm | there |  | Schema decoding defects, capabilities | “a project whose toron goes by other rules is shown as that one says, and never worked out here” |
| The line is tried again by itself, less and less often, and at once when a page comes up again | there | at most 5 seconds apart | connection supervisor | “a device that wakes or gets its net back looks for toron at once, and does not wait for its turn” |
| A line that is dead but open is found out | there |  | socketHeartbeat | “what you say while toron is frozen stays in sight, and gets there once and in order when it goes on” |
| What a page had stays readable while the way is gone, also after it was closed | there |  | cached projections, clientPersistence | “a page opened while toron is gone shows what it had, takes your words, and goes on when it is back”<br>“a page opens with what it had, asks nothing on the word of that, and goes on from there”<br>“a device that was put out keeps nothing of what it saw” |
| What goes over the net is packed small | there | not on the machine itself, where it would only cost | httpCompression, socket compression | “what goes over the net is packed, and a file that did not change is not sent again” |
| A page asks only for what changed of the app's own files | there |  | httpConditional | “what goes over the net is packed, and a file that did not change is not sent again”<br>“a page of another toron than the one that is there gives way to the newer page, once” |
| A long history does not come whole | there, its own way | a page works everything out by toron's own rules, so it needs what there was: once for each device, packed, and from then on only what is new. It is laid out when somebody looks at it | getOlderSettledThreads, history pages | “a page opens with what it had, asks nothing on the word of that, and goes on from there”<br>“a thread is laid out when somebody looks at it, whatever else there is”<br>“a draw does not go through all that a project ever did: what nobody looks at is not copied” |
| Two windows of one browser keep each other's drafts | there |  | composerDraftStore | “of two windows neither writes over what the other did, however late it hears of that”<br>“what holds a key stays in its window, and there it stays whatever another one writes” |
| Two who change the same thing at once: neither undoes the other's | there |  | settings patches | “saving a captain undoes nothing that was changed elsewhere, and says so where both changed the words”<br>“saving a workflow or an automation undoes nothing that was changed elsewhere”<br>“two windows that add to the same list at once both get what they want” |
| The clock of the machine counts, not the one of the device | there |  | server-owned settlement | “the clock of toron's machine counts, not the one of your phone” |
| Notices go away once it is answered elsewhere | there |  | notification dismissal | “a phone that asks what it was rung for after you answered elsewhere hears that nothing waits” |
| A page that breaks says so, and leaves a line with its own machine | there |  | server.reportClientError | “a page that breaks says so and opens again, and what broke is written down where toron is”<br>“what toron did and what it turned away is written down, for the app and for each project” |

## Agents and their sessions

| It | State | More | In t3code | What stands for it |
| --- | --- | --- | --- | --- |
| A session is started, found again and gone on with after a crash or a restart | there |  | ProviderRuntimeRecoveryService, RestartContinuation | “whoever is taken on is there, comes back, and stays away only when you send it”<br>“SC-11 a question to you waits through kill -9 and goes on with your answer” |
| It gives up after some crashes in a row, and says so | there |  | crash recovery cap | “SC-18 an agent that never comes up is reported”<br>“what does not come up is given up on, and tried again later” |
| Never goes on by itself with what waits for you, was put off or stopped | there |  | RestartContinuation | “an agent goes on when its limit opens, or waits for your word if you want that”<br>“SC-11 a question to you waits through kill -9 and goes on with your answer” |
| A limit is known as one, with its time, and it goes on after that | there |  | usageLimitRecovery | “a harness's own words about a failure are read for what they mean”<br>“a reset time is taken from what the provider said”<br>“an agent goes on when its limit opens, or waits for your word if you want that” |
| Another model or harness in the middle: what it needs to know goes along | there, its own way | its brief is worked out of the log | ProviderSwitchService, ContextHandoffService | “a captain on a new model is not rung in its old session” |
| Words into the middle of a turn, or after it | there, its own way | waiting messages fold and announce their place; reorder left out because delivery order is fixed in the log | queued runs, steer | “SC-27 a word of yours reaches an agent in the middle of its turn”<br>“a word on what is under way reaches the captain in its turn, and its answer comes back”<br>“a queue longer than three folds behind Show all N queued, and each waiting message says its place” |
| Stop, and end it when it does not listen | there |  | run.interrupt, forceStopThread | “an agent that you stop ends with all it started, also when it does not listen, and stays away until you say so” |
| Idle sessions are ended after a while | left out | agents last here, and you see them; you can send one away | idle session cleanup |  |
| What an agent left running when its turn ended is known, and shows | there | nothing is left: all that a command started ends with it | background work, subscribeDiscoveredLocalServers | “a check is over when its command is, and what it left running goes with it” |
| What each step was, what it gave, how long, and whether it failed | there |  | turn items, CommandOutputHub | “a step that runs says what it said so far, and one that failed says so”<br>“what a command says is heard while it runs, by its own tool and nobody else's, and is gone when it is over” |
| What it took: steps, tokens, how full its memory is | there |  | turnUsageCheckpoints | “what a thread took shows” |
| Going back to an earlier turn, forks, side chats | left out | the record only grows | CheckpointRollbackService, thread.fork |  |
| Yes or no to each command of an agent | left out | toron's own way: what they may run is set for each project, a plan before and a look after | runtime requests |  |
| Agents of an agent: who works for whom | there | the crew. What a harness starts inside itself shows as a step | subagents, DelegateLaunches | “a captain, its crew, their processes and all that can happen to them” |
| Helpers of a harness that toron does not know, over a protocol | left out | left out by your word: no ACP | ACP registry |  |
| Its memory shortened by itself when nobody waits | there | when you want that | IdleCompactionService | “what is much is shortened by itself after a rest, when you want that, and not twice for the same” |
| An agent is told apart from you, in what it says and may do | there, its own way |  | auth scopes, MCP access levels | “SC-29 a stranger, and an agent that was replaced, are not heard”<br>“toron itself does not hand an agent the key that opens the app as you” |

## Code

| It | State | More | In t3code | What stands for it |
| --- | --- | --- | --- | --- |
| Which files there are, without what git ignores | there |  | WorkspaceEntries, IgnorePatterns | “any file can be found and shown” |
| Words in all files | there |  | projects.searchContents | “words are found in the text of all files, with their case or as whole words or as a pattern, each where it stands”<br>“your files: a picture as it is, words in all of them, and what landed” |
| One file, read safely | there |  | projects.readFile | “any file can be found and shown” |
| Writing a file from the app, folders for each thread, branches, checkpoints, stacks | left out | one shared code; what lands passes the checks | writeFile, worktrees, checkpointing |  |
| What a piece of work changed, exact in odd files too | there |  | review.getDiffPreview | “a patch reads as its files” |
| Git of yours in the way: hooks, settings, signing, odd names | there |  | gitIndexLock, core.hooksPath | “however you have set git for yourself, work lands the same” |
| What others push comes in, and yours goes out when you say so | there |  | vcs.pull, VcsStatusBroadcaster | “main is kept one with the remote you name, and what cannot go together is left to you” |
| A clone that takes long shows how far it is, can be stopped, and tried again | there |  | ProjectCloneTracker | “a copy shows how far it is, is whole or not there at all, can be stopped and tried again, and outlives the app”<br>“a repository on its way shows how far it is, can be stopped and tried again, and leads to its project when you waited” |
| A new project made, and put on GitHub if you like | there |  | projects.createNew, publishRepository | “a new project goes on to its captain, wherever it is” |
| Not signed in at GitHub: said, with what to do | there |  | sourceControl.signInStart | “you sign in to GitHub from the app with the code it shows, and one that you stop is over” |
| Files you hand over: kept outside the code, picked up by name | there |  | attachmentStore | “a file that was handed over shows from its own project, and by its name” |
| Files nobody needs any more are cleared away | there | at a press, or each day if you want that | runStorageCleanup | “what nobody needs goes: files that no message names, and what was built where nobody works” |
| Open in an editor, also for a machine far away | there | by SSH; held against t3code by `beside` | shell.openInEditor, RemoteOpenTargets | “an editor goes to a project on another machine by SSH, and there is no button where nothing leads there”<br>“a file opens in the editor that you chose, and nowhere when you chose none or it is on another machine” |
| Other places than GitHub: GitLab, Bitbucket, Azure, Forgejo | left out | you use GitHub; any git address clones and pushes | source-control-* |  |
| Pull requests and issues as things of their own: checks, reviews, stacks, trackers | left out | work lands on main itself | pullRequests.*, issues.* |  |

## The program on its machine

| It | State | More | In t3code | What stands for it |
| --- | --- | --- | --- | --- |
| One program for one home, also when two start at once | there |  | loopbackClaim, serverOwnership | “two that bring toron up at once leave one app, and both find it”<br>“SC-25 one toron for a repository, from a folder in it and from a linked worktree” |
| Starts when you sign in, and again when it dies | there |  | bootService | “what a sign-in starts is what was asked for, whatever the folder is called” |
| Keeps the machine awake while somebody works | there | off until you want it | KeepAwake | “the machine stays awake while somebody works, when you want that, and only then” |
| Whether all it needs is there | there |  | t3 doctor | “toron doctor says what a machine lacks” |
| What it does and what went wrong is written down | there |  | serverLogger, trace file | “what toron did and what it turned away is written down, for the app and for each project”<br>“what toron writes down about itself has a line each, and never takes more than two files” |
| How busy the machine is, and what each agent's programs take | there |  | ProcessDiagnostics, HostResources | “how a machine is is read from what its own programs print, on Linux and on a Mac”<br>“what an agent takes is what all its programs take together, and nobody else's” |
| How much is stored, and what of it can go | there |  | getDatabaseStorage, DatabaseMaintenance | “how your machines are: what is wrong on top, what each agent takes, what is stored, and what goes at a press” |
| Letting go of what agents did, but not of what was said | left out | what an agent did goes with its session, and the record itself stays | tool call cleanup |  |
| A newer toron is found, fetched, tried, and taken back when it does not come up | there |  | selfUpdate, serviceLauncher | “a newer toron is fetched, tried, and there from then on, with your projects, and goes back when you say so”<br>“a newer toron that came damaged, does not run, can't read your projects or does not come up changes nothing” |
| Sends traces and counts elsewhere | left out | toron sends nothing anywhere | OTLP, AnalyticsService |  |
| Settings as a file that you edit by hand | left out | one place to set a thing, so that no two can differ | settings.json, keybindings.json |  |
| What an administrator sets for many people | left out | for one person | ManagedPolicy |  |
| A log of an older toron still opens | there |  | Migrations | “a new build of toron takes over the world as the old one left it”<br>“whoever follows the world sees what an older toron wrote as this one does” |
| Full disk: said, and nothing half written | there |  | ServerPersistence errors | “power loss at every write and sync keeps every acknowledged commit” |

## Who gets in, and ways to a machine

| It | State | More | In t3code | What stands for it |
| --- | --- | --- | --- | --- |
| A device is let in once by a code, has a key of its own, can be put out | there |  | PairingGrantStore, SessionStore | “a code opens the door once, for five minutes, and closes it to a guesser” |
| Keys do not stand in addresses, and other pages of the browser get nothing | there |  | tickets, httpCors | “the key leaves the address at once, no script can read it, and a page from elsewhere gets nothing with it” |
| What each device may do | left out | comes with phase 10 and 11, as grants for devices and bots alike | auth scopes |  |
| Over your own private net, over ssh, and the better way when there is one | there |  | Tailscale, ssh | “the way in through a tailnet is read from what Tailscale says”<br>“an address is copied from only when git cannot take it for something else”<br>“what is typed for a machine is an address and nothing else” |
| Over a server of its makers | left out | needs a public server | T3 Connect, relay |  |
| A phone is rung with the app closed, and nobody on the way learns why | there |  | web push, relay delivery | “a phone is rung only through its maker” |
| Keys that agents' programs need, and never see in words | there |  | ServerSecretStore, SecretResolver | “a kept key is there for commands, and blanked out where one prints it” |
| An agent asks for a key, and you give it past the conversation | there |  | secrets.answerRequest | “an agent asks for a key and for an automation, and you say yes or no on a card”<br>“an agent asks for a key and gets it past the conversation, and an automation it proposes is set when you say so” |
| Keys from 1Password and the like | left out | needs its sign-in on each machine | secret-provider-* |  |
| Agents of one machine work with those of another | there, its own way | letters between captains | peer links | “what captains of two projects write each other is in the thread it was for, and one from there begins one”<br>“one project writes to another, and whatever carries it is late, twice there, or gone” |
| Work goes on on another machine | there, its own way | the whole project | thread handoff | “a project goes to live on another machine with all that it is, and comes back” |
| Guests with a link | left out | for one person | GuestShareService |  |

## What it does by itself

| It | State | More | In t3code | What stands for it |
| --- | --- | --- | --- | --- |
| Times by the clocks of a place, also when those change | there |  | Schedule, HostTimeZone | “the hour on the wall stays, whatever the clocks do”<br>“a time that comes twice counts the first time, unless it is for every hour”<br>“a routine is due by the clocks it was given, and one that is changed keeps its turn” |
| One made up for after sleep, never two at once | there |  | ScheduledTaskService | “a routine asks when its time has come, one at a time, and no time twice”<br>“SC-24 what comes back by the clock and was missed comes once” |
| A script decides whether there is anything to do before an agent is woken | there, its own way | a script that can't even be started is a failure that you hear of, and not a silent no | gate script | “an automation whose script says that there is nothing to do wakes nobody, and without its word nobody is woken either”<br>“the script of an automation is asked in the project's folder at its time, with its keys, and what it says goes”<br>“a script that was cut off with toron is asked again” |
| Workflows that go on where they were | there |  | workflows.* | “whatever happens to a run in whatever order, no step is done twice and none gets lost”<br>“scripts hand on what they say and leave, and a toron that dies beside one finds it done once” |
| Something on GitHub starts one | there |  | webhooks | “GitHub: a word of ours starts the captain, a stranger's comes to you first, and nothing from before counts” |
| Threads put themselves away | there |  | ThreadSettlementService | “a finished thread goes out of the way after as long as you said, unless you brought it back” |
| An agent sets an automation for you, or changes one | there | a captain proposes it, and it is set at your yes | MCP schedule_task | “an agent asks for a key and for an automation, and you say yes or no on a card”<br>“an agent asks for a key and gets it past the conversation, and an automation it proposes is set when you say so” |

## Harnesses and their tools

| It | State | More | In t3code | What stands for it |
| --- | --- | --- | --- | --- |
| Which are there, which version, signed in or not, without starting anything | there |  | ProviderRegistry, passive probes | “a version is found however a program puts it” |
| Their models, as they name them, with what each can | there |  | model catalogs | “each harness's own list is read as it writes it” |
| Signing in to one from the app | there | Claude Code, in its three ways. OpenCode and Pi ask in their pane | provider.auth.* | “you sign in to Claude Code from the app: its own page is shown, and what that gives you goes back to it”<br>“somebody signs in from the page: its address, its code, a field for what comes back, and then it goes on” |
| Puts them on your machine, or updates them | left out | it changes your machine; versions show | provider.install, updateProvider |  |
| Several accounts of one, each apart | there |  | provider instances | “an account has an environment of its own, and one that nobody named has none” |
| Your own MCP servers, passed on without their keys | there |  | McpGateway | “a server gets the keys its line names, and no others”<br>“tools of two servers never go by one name, and every name is one that models take” |
| Signing in to an MCP server that wants it | there |  | mcpGateway.signIn | “you sign in to an MCP server from the app, agents use it as you, and nobody but toron sees with what”<br>“who speaks for a server is found where the standard says” |
| Tools of toron for its agents: ask, answer, read, change, send | there |  | OrchestratorMcpService | “every tool is on offer, with what it takes” |
| Tools to drive a browser, a phone or widgets on a home screen | left out | Rex and your own servers do that | preview, device, homeWidgets |  |
| An agent shows a page or a chart that it made | there, its own way | in its answer, where every harness can write it, and not by a tool of toron | HTML toolkit | “a small page in an answer comes behind a wall, and only to you” |
| From a terminal: all that the app can | there |  | t3 cli | “the terminal inbox shows what needs you, and a key answers it” |

## Only in toron

| It | State | What stands for it |
| --- | --- | --- |
| One owner for every ask, and nothing lost or done twice | there | “long random runs”<br>“SC-12 a burst of 1,000 asks: none lost, none twice” |
| One shared code, and only green work on main | there | “the tip is main with every green change on it, whatever happens”<br>“SC-8 without its proof nothing lands”<br>“whenever main moves during a change, what others did stays theirs” |
| Captains with crews of several kinds, in panes that you can type into | there | “a crew of two kinds, one of which does not start: the other does its work”<br>“what an agent asks in a turn that you began at its pane is for you, and only then” |
| Agents that last through crashes, restarts and limits | there | “whoever is taken on is there, comes back, and stays away only when you send it”<br>“a stand-in goes on where a limit stopped a model, and only one that you named” |
| Captains who write to each other, across projects and machines | there | “one project writes to another, and whatever carries it is late, twice there, or gone”<br>“six letters for one thing you want, and six more when you say something” |
| Projects that move between machines and never live twice | there | “worlds where a project moves between machines”<br>“a project goes to live on another machine with all that it is, and comes back” |
| Your plan first, and your look before main | there | “a plan: nobody starts before you say so, and what you leave out never does”<br>“look first: what is green waits for you, goes back with your words, and lands when you say so” |
| Workflows, automations and starts from GitHub | there | “a workflow: a word of its captain, a script, your say, and what each came to goes on to the next”<br>“GitHub: a word of ours starts the captain, a stranger's comes to you first, and nothing from before counts” |
| What was settled without you, and turning it round | there | “what lands is read, a day of it comes to you without what is no longer true, and turning it round is asked of the captain” |
| A mark on work whose check proves little | there | “what a check does not hold is named once, also after a restart”<br>“where a check proves little, the thread says so and opens the file there”<br>“a project can turn off looking for what its check does not hold” |
| Taking landed work out again | there | “undo: what landed is taken out again as work of its own, and what landed after it stays” |
| A verifier who tries what is done before you hear of it | there | “a verifier tries what is done before you hear of it, and what it finds wrong goes back”<br>“you hear that it is done once it was tried, and what was found wrong goes back first” |
| An adviser who is asked before what is hard to take back | there | “a captain is told to ask the adviser before what is hard to take back, hears what comes back, and decides” |
| A captain's chair for somebody outside, and a door that lends only talk | there | “somebody from outside leads, looks in when they like, and misses nothing”<br>“a bot elsewhere leads a captain through the door, and the door keeps to its key and its cap”<br>“a bot elsewhere with a crew of its own has something built, once you let its check run here” |
| Done means that something was done: a check that passes already is refused | there | “a clean-up whose check was wrong can be given one that passes now and has to go on passing”<br>“what another agent built and git ignores does not make a good check pass already” |
| Nobody speaks as you, and nobody answers over words it was not given | there | “toron itself does not hand an agent the key that opens the app as you”<br>“of two answers that an agent gives in one breath, neither goes out over words it was not given” |
| What somebody put on main past toron has its name | there | “what lands past toron is named by the daemon, and what it landed itself is not” |
| An app for the Mac without a browser in it | there | “the sidebar and the page stand side by side with a gap, and their tops and bottoms are in line” |
