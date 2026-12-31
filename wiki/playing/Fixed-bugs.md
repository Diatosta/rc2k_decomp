# Fixed bugs

*Category: [About](About)*

The original game's bugs that this version puts right, and a few of this version's own additions
(network replays, the handheld, the installer), one line each: the bug, and what a player
could see or hear of it. Many were never seen in play and were found by reading the game's code.
A bug's name leads to its full entry in [Fixed bugs in detail](Fixed-bugs-in-detail): the mistake,
how it was found and what the game does now.

## In a race

| Bug | What a player saw |
| --- | --- |
| [A gap of ten minutes or more on the progress bar lost its tens of minutes](Fixed-bugs-in-detail#a-gap-of-ten-minutes-or-more-on-the-progress-bar-lost-its-tens-of-minutes) | A gap of 10:30.00 showed as 0:30.00, and one of 12:00.00 as 2:00.00. |
| [Some cars were shown as another car beside the clocks of the progress bar](Fixed-bugs-in-detail#some-cars-were-shown-as-another-car-beside-the-clocks-of-the-progress-bar) | A bonus car (the Skip, the Potato and the others) ahead or behind had the small picture of a Mitsubishi Evo. |
| [A time trial timed a car against the best drives of faster classes](Fixed-bugs-in-detail#a-time-trial-timed-a-car-against-the-best-drives-of-faster-classes) | Splits compared an A7 or A6 car with the A8 cars and their times, so a good drive looked seconds slow. |
| [The race clock started again after an hour](Fixed-bugs-in-detail#the-race-clock-started-again-after-an-hour) | A time of an hour or more went back to 00:00.00. The game's stages never last an hour; a mod's rally that joins them does. |
| [The Seat Cordoba lost its roll cage instead of its rear bumper](Fixed-bugs-in-detail#the-seat-cordoba-lost-its-roll-cage-instead-of-its-rear-bumper) | The Cordoba's rear bumper never fell off: the roll cage vanished from the cabin instead. |
| [Crash driving over mud (particle ring full)](Fixed-bugs-in-detail#crash-driving-over-mud-particle-ring-full) | Driving through mud could end the game with a "Guru Meditation" error. |
| [The frame rate never measured below some 28 frames a second](Fixed-bugs-in-detail#the-frame-rate-never-measured-below-some-28-frames-a-second) | On a fast processor the frame rate stayed at its last value and its text was not drawn. |
| [The second player's car is not repaired between split-screen stages](Fixed-bugs-in-detail#the-second-players-car-is-not-repaired-between-split-screen-stages) | In a split-screen rally player two's car kept its damage from stage to stage; player one's started as new. |
| [The pictures steer the race's random numbers](Fixed-bugs-in-detail#the-pictures-steer-the-races-random-numbers) | Nothing a player could notice: the same drive was never the same twice. |
| [Tyre wear on snow, ice, water, dust and grass taken from the wrong surface](Fixed-bugs-in-detail#tyre-wear-on-snow-ice-water-dust-and-grass-taken-from-the-wrong-surface) | Nothing on the game's stages; it would show on a stage made with surface noise. |
| [A scene object whose kind slot was never filled ended the game](Fixed-bugs-in-detail#a-scene-object-whose-kind-slot-was-never-filled-ended-the-game) | The game ended in the middle of some long stages in a championship or the arcade. |
| [The windscreen Pong's bat never moved](Fixed-bugs-in-detail#the-windscreen-pongs-bat-never-moved) | A ball and a bat are drawn and the ball bounces, but the bat stays where it is: the game cannot be played. |
| [The tyre change's title cut at both ends](Fixed-bugs-in-detail#the-tyre-changes-title-cut-at-both-ends) | The first and last letters of the title were half drawn, cut straight at the strip's edges, at every screen size. |
| [The upper player's needle sign followed the lower player's](Fixed-bugs-in-detail#the-upper-players-needle-sign-followed-the-lower-players) | The upper player's needle sign could be the lower player's. |

## Menus and results

| Bug | What a player saw |
| --- | --- |
| [The ending scenes (a championship's or an arcade level's finish, the credits' demonstration) drew at 800 x 600](Fixed-bugs-in-detail#the-ending-scenes-a-championships-or-an-arcade-levels-finish-the-credits-demonstration-drew-at-800-x-600) | The scene was drawn in a 800 x 600 frame and stretched to the window: blurred in a big window, and 4:3 whatever the window's shape. |
| [The results pages' arrows paged past the rows (caption "4294967294-7", empty tables)](Fixed-bugs-in-detail#the-results-pages-arrows-paged-past-the-rows-caption-4294967294-7-empty-tables) | With one page of results the "<" arrow showed an empty table and a caption such as "4294967294-7". |
| [A stage with no race left the screen in the race's mode](Fixed-bugs-in-detail#a-stage-with-no-race-left-the-screen-in-the-races-mode) | With a race drawn larger than 800 x 600, the game could end at the next results page. |
| [A button held at the end of a race went on pressing in the results](Fixed-bugs-in-detail#a-button-held-at-the-end-of-a-race-went-on-pressing-in-the-results) | This version's own: with a gamepad, a button held a moment too long while leaving a race walked on through the pages after it, even into a new race. |
| [The button that resumes a race also changed gear](Fixed-bugs-in-detail#the-button-that-resumes-a-race-also-changed-gear) | With a gamepad, the button that goes on with a stopped race is also the gear down: the car changed down as the race went on. |
| [Escape on the "leave?" question leaves the screen anyway](Fixed-bugs-in-detail#escape-on-the-leave-question-leaves-the-screen-anyway) | Saying no to "leave?" with Escape ended a loaded championship anyway. |
| [The intro plays over and over after a race left by the quit question](Fixed-bugs-in-detail#the-intro-plays-over-and-over-after-a-race-left-by-the-quit-question) | After a race left by the quit question, the intro played again and again, never the credits' race. |
| [Closing the window leaves the game running](Fixed-bugs-in-detail#closing-the-window-leaves-the-game-running) | Closed during a film or a menu, the game goes on running with no window and takes no input; it has to be ended from the task manager. |
| [The "leave?" question loops once the game is quitting](Fixed-bugs-in-detail#the-leave-question-loops-once-the-game-is-quitting) | Once quitting, the menus never got out; with the window closed (the previous fix) the program waited for its 5-second safety net. |
| [The section best times drew a second, wrong sprite](Fixed-bugs-in-detail#the-section-best-times-drew-a-second-wrong-sprite) | Nothing: the screen cannot be reached in the game. |
| [The championship's welcome speech cannot be skipped](Fixed-bugs-in-detail#the-championships-welcome-speech-cannot-be-skipped) | Choosing a car for a championship froze the window for the speech, about 25 seconds. |
| [A championship's settings stay after it](Fixed-bugs-in-detail#a-championships-settings-stay-after-it) | After a championship, a single rally or the arcade started with the championship's car, gearing and controls, for good. |
| [The first intro film's pictures late against its sound on the handheld](Fixed-bugs-in-detail#the-first-intro-films-pictures-late-against-its-sound-on-the-handheld) | The first intro film (`MFLOGO.MPG`) ran up to a second behind its sound on the handheld; the second film was in step. |
| [The drive page with 25 drives lists an item that is not a drive](Fixed-bugs-in-detail#the-drive-page-with-25-drives-lists-an-item-that-is-not-a-drive) | Not seen: a PC with 25 drives would list a garbage item after them. |
| [The first logo film played only on 16-bit screens](Fixed-bugs-in-detail#the-first-logo-film-played-only-on-16-bit-screens) | With the menus at 32 bits (every saved set of options of today) the first logo was never seen. |
| [A key blinks on for ever after Escape on the "redefine keys" pages](Fixed-bugs-in-detail#a-key-blinks-on-for-ever-after-escape-on-the-redefine-keys-pages) | After pressing Escape instead of a key, the chosen key's slot kept blinking, on every player's page, until some key was stored somewhere. |
| [Filled rectangles drawn nothing on a 32-bit screen](Fixed-bugs-in-detail#filled-rectangles-drawn-nothing-on-a-32-bit-screen) | A message box had no back, the installer's percentages piled up, the tyre change's texts were written over each other. |
| [The drivers were never shuffled at a championship's start](Fixed-bugs-in-detail#the-drivers-were-never-shuffled-at-a-championships-start) | The computer drivers' order in a championship was the same at every event. |
| [The players' results page: a cut time, extra rows and a stray sprite](Fixed-bugs-in-detail#the-players-results-page-a-cut-time-extra-rows-and-a-stray-sprite) | With three players the third time was cut ("37.49" for "01:37.49"); with two the page had two rows of someone else's data. |
| [A time trial's top speed drawn over the best time's car](Fixed-bugs-in-detail#a-time-trials-top-speed-drawn-over-the-best-times-car) | The best time's row showed two car pictures on top of each other and the top speed's row none. |
| [The fastest line missing from a record page with fewer than ten times](Fixed-bugs-in-detail#the-fastest-line-missing-from-a-record-page-with-fewer-than-ten-times) | The "fastest" line was left out of a short record list; a time trial's results page for one ended the game. |
| [A spaced-out empty menu text drew what the line buffer held](Fixed-bugs-in-detail#a-spaced-out-empty-menu-text-drew-what-the-line-buffer-held) | An empty spaced item could show stray characters of an earlier line (none of the shipped menus has one). |
| [The overall rally results judged a player's row by the stage time](Fixed-bugs-in-detail#the-overall-rally-results-judged-a-players-row-by-the-stage-time) | A player who had no time in the last stage but a rally total (or the other way round) was shown with the wrong text in place of the total. |
| [A class with only the fourth player in it had no results page](Fixed-bugs-in-detail#a-class-with-only-the-fourth-player-in-it-had-no-results-page) | With four players, a class holding only the fourth player's car was skipped in the class results. |
| [Right-aligned buttons drawn as two](Fixed-bugs-in-detail#right-aligned-buttons-drawn-as-two) | Wide right-aligned buttons had a second end piece and an extra button drawn over or beside them. |
| [Enter did nothing on a player's name now and then](Fixed-bugs-in-detail#enter-did-nothing-on-a-players-name-now-and-then) | Enter on a name item occasionally seemed ignored; pressing it again worked. |
| [The overall rally results held a large field to the wrong number](Fixed-bugs-in-detail#the-overall-rally-results-held-a-large-field-to-the-wrong-number) | With a field of more than 171 entries the page counted 81. |
| [Polish letters could not be typed and were lost on this version's own pages](Fixed-bugs-in-detail#polish-letters-could-not-be-typed-and-were-lost-on-this-versions-own-pages) | In the Polish game "Łukasz Żółć" typed as a name came out as "ukasz ó", and a Polish letter was a `?` or missing in a mod's HUD and on the pages this version adds. |

## Replays

| Bug | What a player saw |
| --- | --- |
| [A damaged part broke off when a frame was drawn, not by the steps](Fixed-bugs-in-detail#a-damaged-part-broke-off-when-a-frame-was-drawn-not-by-the-steps) | A race and its replay could break a part of the car off a few steps apart, or a second apart: the part flew off from another place. How the car drives did not change. |
| ["Get ready" showed in a replay wherever it was played from, and with the HUD off](Fixed-bugs-in-detail#get-ready-showed-in-a-replay-wherever-it-was-played-from-and-with-the-hud-off) | A replay played from the middle showed "get ready" for three seconds, also with its HUD off. |
| [A replay of a reversed stage played the stage forwards](Fixed-bugs-in-detail#a-replay-of-a-reversed-stage-played-the-stage-forwards) | Hardly visible: the progress along the course counted backwards and what follows the direction was the other way's. |
| [A replay watched later showed the wrong rev counter dial](Fixed-bugs-in-detail#a-replay-watched-later-showed-the-wrong-rev-counter-dial) | A replay watched after a restart or another race showed another car's rev counter dial. |
| [A replay showed the wheels of the tyres last chosen, not of its race](Fixed-bugs-in-detail#a-replay-showed-the-wheels-of-the-tyres-last-chosen-not-of-its-race) | A car that had raced on gravel tyres could stand on tarmac wheels in its replay, or the other way round. |
| [The replay viewer hid the hours of a long replay's times](Fixed-bugs-in-detail#the-replay-viewer-hid-the-hours-of-a-long-replays-times) | A replay of 1:30:00 showed its total as "30:00.00". |
| [Split-screen divider left in a replay](Fixed-bugs-in-detail#split-screen-divider-left-in-a-replay) | After a split-screen race, the replay shows the black divider across the middle (with the two players' HUD) until the HUD is hidden. |
| [A damaged replay file picks a camera from outside its table](Fixed-bugs-in-detail#a-damaged-replay-file-picks-a-camera-from-outside-its-table) | Only with a damaged replay file: the camera was read from memory well past its table. |
| [Typing a replay's name changed the saved games' list](Fixed-bugs-in-detail#typing-a-replays-name-changed-the-saved-games-list) | Clearing or deleting a letter of a replay's name left the name as it was on screen and cut or blanked the name of the saved game in the same slot. |
| [A replay's camera taken over by the recorded change-view key](Fixed-bugs-in-detail#a-replays-camera-taken-over-by-the-recorded-change-view-key) | A camera chosen in the replay viewer cut to other views where the driver had pressed the key. |
| [A network replay's car could not be changed](Fixed-bugs-in-detail#a-network-replays-car-could-not-be-changed) | In a replay of a network race the second car could not be watched, whichever player had saved it. |
| [The second car of a network race's replay made no sound](Fixed-bugs-in-detail#the-second-car-of-a-network-races-replay-made-no-sound) | With the replay's second car shown (the viewer's view item), the engine and the other car sounds were silent; the first car had them. |
| [A replay that filled its index ended the game](Fixed-bugs-in-detail#a-replay-that-filled-its-index-ended-the-game) | Only on a stage of about an hour of race time. |
| [The replay's far cameras read unrelated numbers for what they hide](Fixed-bugs-in-detail#the-replays-far-cameras-read-unrelated-numbers-for-what-they-hide) | A handful of pixels at a hedge's top; one camera showed tyre marks the others hid. |
| [A saved replay showed other places at the checkpoints than the race](Fixed-bugs-in-detail#a-saved-replay-showed-other-places-at-the-checkpoints-than-the-race) | A car that passed a checkpoint 1st showed something like 46th there in the saved replay. |
| [The replay viewer's two-player pictures were the other way round](Fixed-bugs-in-detail#the-replay-viewers-two-player-pictures-were-the-other-way-round) | Choosing the two cars together, the item's picture showed the players the other way round from the screen. |
| [A replay viewer's still frame ignored the layout until first played](Fixed-bugs-in-detail#a-replay-viewers-still-frame-ignored-the-layout-until-first-played) | Until first played, the viewer showed the first car alone whatever the car item chose. |
| [A replay opened by its path was saved with another race's seconds](Fixed-bugs-in-detail#a-replay-opened-by-its-path-was-saved-with-another-races-seconds) | A replay started with `--replay <file>` and saved, or made into a video, from the viewer was damaged or another race. |
| [The replay viewer ignored the graphics options](Fixed-bugs-in-detail#the-replay-viewer-ignored-the-graphics-options) | The same replay looked darker and flatter opened at the game's start than after a race. |

## Network play

| Bug | What a player saw |
| --- | --- |
| [Another player's car was damaged and worn differently on each machine](Fixed-bugs-in-detail#another-players-car-was-damaged-and-worn-differently-on-each-machine) | The other player's car smoked, lost parts or stood broken on your screen while its driver's was sound, or the other way round. |
| [The first two cars of a network race ran on the tyres of each machine's last race](Fixed-bugs-in-detail#the-first-two-cars-of-a-network-race-ran-on-the-tyres-of-each-machines-last-race) | Two players' cars gripped as the machine's last single race had left them, and the other's car slid and wore otherwise on each screen. |
| [Network race: the computer drivers' cars drifted apart once the host had finished](Fixed-bugs-in-detail#network-race-the-computer-drivers-cars-drifted-apart-once-the-host-had-finished) | With the host finished and two or more players still racing, each player saw the computer cars in different places. |
| [Network race: a player who left while the race loaded kept everyone waiting](Fixed-bugs-in-detail#network-race-a-player-who-left-while-the-race-loaded-kept-everyone-waiting) | The host, and every other player with it, stayed on the loading screen for good, with no way on but to quit; the race never started. |
| [Network race messages with a car's place below zero were refused](Fixed-bugs-in-detail#network-race-messages-with-a-cars-place-below-zero-were-refused) | The other player's car stood still or sat far off over most of some stages. |
| [A full-length chat message writes past its buffer](Fixed-bugs-in-detail#a-full-length-chat-message-writes-past-its-buffer) | Not seen: a chat message of the full length wrote one byte past its room. |
| [A long chat message overruns the chat line](Fixed-bugs-in-detail#a-long-chat-message-overruns-the-chat-line) | Not seen: another player's long chat message could overwrite the game's data. |
| [A network message can end or stall another player's race](Fixed-bugs-in-detail#a-network-message-can-end-or-stall-another-players-race) | A damaged message from another player could stop a race or drop its frame rate to almost nothing. |
| [A modified player can send the lobby a car that does not exist](Fixed-bugs-in-detail#a-modified-player-can-send-the-lobby-a-car-that-does-not-exist) | A modified game could end the game of every other player in the lobby. |
| [Any player could pass for the host](Fixed-bugs-in-detail#any-player-could-pass-for-the-host) | A modified game could send the host's orders (wait, chat lines, the computer cars' moves). |
| [A chat line or a loading figure could show under the wrong player](Fixed-bugs-in-detail#a-chat-line-or-a-loading-figure-could-show-under-the-wrong-player) | When a player left, a chat line or a loading figure showed against the next player. |
| [One long network message stops all network messages](Fixed-bugs-in-detail#one-long-network-message-stops-all-network-messages) | A message longer than the game can take kept every later message from being read. |
| [A network client's cockpit does not animate](Fixed-bugs-in-detail#a-network-clients-cockpit-does-not-animate) | On the joining machine the driver's arms did not move and the windscreen glare was missing. |
| [Cars warp and jerk in network races](Fixed-bugs-in-detail#cars-warp-and-jerk-in-network-races) | The other player's car jerked, and now and then jumped tens of metres back along the road. |
| [A network client's dashboard is blurred](Fixed-bugs-in-detail#a-network-clients-dashboard-is-blurred) | A client's dashboard and other cockpit textures were visibly blurred compared with the host's. |
| [Race messages lost their bytes when they arrived out of order](Fixed-bugs-in-detail#race-messages-lost-their-bytes-when-they-arrived-out-of-order) | A late message lost an update of the other car. |
| [Accented letters in a player's name were lost online](Fixed-bugs-in-detail#accented-letters-in-a-players-name-were-lost-online) | A Polish or other accented name reached the lobby with letters missing or wrong, and `/kick` with that name found nobody. |
| [Racing against a Clio closed a game that has no Clio](Fixed-bugs-in-detail#racing-against-a-clio-closed-a-game-that-has-no-clio) | An edition without the update disc (the Polish one) ended when another player's Clio joined the race. |
| [A refused player was not told why](Fixed-bugs-in-detail#a-refused-player-was-not-told-why) | A joiner with a wrong password could be told only that the connection was lost. |
| [A lobby kept showing after its session was gone](Fixed-bugs-in-detail#a-lobby-kept-showing-after-its-session-was-gone) | The joiner stayed in a lobby that no longer worked (a frozen list of players) instead of going back to the join screen. |
| [The network lobby's total drawn at the wrong height](Fixed-bugs-in-detail#the-network-lobbys-total-drawn-at-the-wrong-height) | The totals of players still to finish sat a few pixels lower than the others'. |
| [Escape on the sessions list said the session failed](Fixed-bugs-in-detail#escape-on-the-sessions-list-said-the-session-failed) | The message "session failed" came up after backing out of the list. |
| [Lobby chat lines of narrow letters could fill the chat's buffer](Fixed-bugs-in-detail#lobby-chat-lines-of-narrow-letters-could-fill-the-chats-buffer) | A modified game in the lobby could end every machine's game. |
| [A network race's debug log told a finished player silent](Fixed-bugs-in-detail#a-network-races-debug-log-told-a-finished-player-silent) | Nothing; the log and the debug window's Network tab only. |
| [Other players were hidden under the own marker on a network race's progress bar](Fixed-bugs-in-detail#other-players-were-hidden-under-the-own-marker-on-a-network-races-progress-bar) | Only the own arrow showed on the progress bar. |
| [One computer driver's stuck check sent every other bot reversing in a network race](Fixed-bugs-in-detail#one-computer-drivers-stuck-check-sent-every-other-bot-reversing-in-a-network-race) | Once the host or some computer cars had finished, the others drove backwards into walls or stood still. |
| [A joiner could mark itself the host and set the race for everybody](Fixed-bugs-in-detail#a-joiner-could-mark-itself-the-host-and-set-the-race-for-everybody) | Nothing with honest programs: a changed program that joined could set the stage, the direction, the opponents and the ghost mode on every computer. |
| [A joiner waiting for the race's start stayed on the loading screen when the host left](Fixed-bugs-in-detail#a-joiner-waiting-for-the-races-start-stayed-on-the-loading-screen-when-the-host-left) | If the host left while the others were loading, their loading screen stood still until Escape. |

## Sound and music

| Bug | What a player saw |
| --- | --- |
| [Sounds stuck on after a stage ends (lost sound commands)](Fixed-bugs-in-detail#sounds-stuck-on-after-a-stage-ends-lost-sound-commands) | The engine sound or a stage's loop kept playing over the results and the menus. |
| [The music can hang the sound](Fixed-bugs-in-detail#the-music-can-hang-the-sound) | The music stops and the sound effects stop answering (the audio thread no longer takes commands), until the game is closed. |
| [Changing the sound mode leaves the music playing](Fixed-bugs-in-detail#changing-the-sound-mode-leaves-the-music-playing) | Changing the sound options does not stop the music before the device it plays on is closed and reopened (a glitch or a cut at the change). |
| [Quitting leaves the music and the stream playing](Fixed-bugs-in-detail#quitting-leaves-the-music-and-the-stream-playing) | Nothing seen: the music was left to the end of the program to be closed. |
| [No music in races with the Dolby mode, and the Dolby mode's quieter, harsher effects](Fixed-bugs-in-detail#no-music-in-races-with-the-dolby-mode-and-the-dolby-modes-quieter-harsher-effects) | With Dolby chosen in the advanced audio options, races have no music, and the effects are clearly quieter than in the other modes, with a harsh edge. |
| [The course's sounds placed from the mirror's camera](Fixed-bugs-in-detail#the-courses-sounds-placed-from-the-mirrors-camera) | With the mirror on, the course's sounds on the left were heard on the right. |
| [The race's sounds steer the race's random numbers](Fixed-bugs-in-detail#the-races-sounds-steer-the-races-random-numbers) | Nothing a player could notice: the sounds changed the mud thrown and the replay's camera choices. |
| [The race's sounds placed from the mirror's camera](Fixed-bugs-in-detail#the-races-sounds-placed-from-the-mirrors-camera) | With the mirror on, the car's sounds were turned half round. |
| [The reverb can be chosen from a half-made sum](Fixed-bugs-in-detail#the-reverb-can-be-chosen-from-a-half-made-sum) | At most a moment of the wrong reverb. *No longer in the game: it has no reverb now.* |
| [The reverb chosen by the mirror or the other player](Fixed-bugs-in-detail#the-reverb-chosen-by-the-mirror-or-the-other-player) | With a sound card of the time, the reverb could follow the mirror or the other player's surroundings. *No longer in the game: it has no reverb now.* |
| [A sound that could not be started would have slowed the audio thread to one turn a second](Fixed-bugs-in-detail#a-sound-that-could-not-be-started-would-have-slowed-the-audio-thread-to-one-turn-a-second) | Sounds would have come up to a second late. |
| [The menus' tune not restarted after a saved replay](Fixed-bugs-in-detail#the-menus-tune-not-restarted-after-a-saved-replay) | The menus stayed silent after watching a saved replay. |
| [The music volume's "up" key in a race set a stale number plus four](Fixed-bugs-in-detail#the-music-volumes-up-key-in-a-race-set-a-stale-number-plus-four) | After the music's volume had been changed in the race, raising it set it to the saved level plus four, not to the current volume plus four. |
| [A streamed sound played what follows its data in the file](Fixed-bugs-in-detail#a-streamed-sound-played-what-follows-its-data-in-the-file) | A WAV file with anything after its sound (a list of tags, as sound editors write) ended with a short burst of noise. Not known in the game's own files. |

## Drawing

| Bug | What a player saw |
| --- | --- |
| [The back of a two-sided triangle seen from behind drew a needle to the car](Fixed-bugs-in-detail#the-back-of-a-two-sided-triangle-seen-from-behind-drew-a-needle-to-the-car) | A thin stretched face ran from a hedge or a tree wall to the car and swung with it. |
| [Faces a hand apart swapped places across a wide window (a fence through a banner, a broken shadow)](Fixed-bugs-in-detail#faces-a-hand-apart-swapped-places-across-a-wide-window-a-fence-through-a-banner-a-broken-shadow) | In a wide window fence rails near the edge showed through a banner, and the car's shadow lost patches. |
| [A car's shadow had holes where a long road face lay under the car](Fixed-bugs-in-detail#a-cars-shadow-had-holes-where-a-long-road-face-lay-under-the-car) | A light patch with straight edges was cut out of the car's shadow, which seemed to flicker. |
| [Some cars' marks lose their depth bias](Fixed-bugs-in-detail#some-cars-marks-lose-their-depth-bias) | With those cars the tyre marks were drawn at the wrong depth. |
| [More than 256 flares in a frame overwrite other data](Fixed-bugs-in-detail#more-than-256-flares-in-a-frame-overwrite-other-data) | Not seen: a frame with more than 256 flares overwrote other data. |
| [Course faces drawn with the last face's depth setting](Fixed-bugs-in-detail#course-faces-drawn-with-the-last-faces-depth-setting) | Rare and a few pixels at most: a shape behind another could show through for a frame. |
| [An object with many faces writes over the object tables](Fixed-bugs-in-detail#an-object-with-many-faces-writes-over-the-object-tables) | Nothing with the game's own objects; one of more than 1,024 faces would break the objects drawn after it. |
| [Each view lit by what the view before it left](Fixed-bugs-in-detail#each-view-lit-by-what-the-view-before-it-left) | Barely visible: only the snowflakes' tint, by at most one step in 255, in a few frames with the mirror on. Not reported. |
| [The mirror's backdrop drawn with whatever the last polygon left](Fixed-bugs-in-detail#the-mirrors-backdrop-drawn-with-whatever-the-last-polygon-left) | Nothing visible. |
| [The rain's streaks given an absurd depth value](Fixed-bugs-in-detail#the-rains-streaks-given-an-absurd-depth-value) | Nothing on a PC; on the handheld the rain could be heard but not seen. |
| [A car's lights chosen by the other player's camera](Fixed-bugs-in-detail#a-cars-lights-chosen-by-the-other-players-camera) | After a camera change the car's lights followed the old camera for one frame. |
| [The lamps a view starts from taken from whichever view was drawn last](Fixed-bugs-in-detail#the-lamps-a-view-starts-from-taken-from-whichever-view-was-drawn-last) | Nothing seen. |
| [A reflective face's shine scaled by the previous polygon's fog](Fixed-bugs-in-detail#a-reflective-faces-shine-scaled-by-the-previous-polygons-fog) | The car's reflection was a little stronger or weaker depending on what was drawn just before it. |
| [A loading-bar frame that could not be drawn ended the game](Fixed-bugs-in-detail#a-loading-bar-frame-that-could-not-be-drawn-ended-the-game) | Switching away from the window or losing the display surfaces during a stage load would have ended the game instead of only pausing the bar. |
| [A race frame that could not be shown ended the game](Fixed-bugs-in-detail#a-race-frame-that-could-not-be-shown-ended-the-game) | A display hiccup during a race would have ended the game. |
| [The menus took the last race's mipmapping](Fixed-bugs-in-detail#the-menus-took-the-last-races-mipmapping) | The menus could look slightly different after a race. |
| [The course grid's edge and the last course record](Fixed-bugs-in-detail#the-course-grids-edge-and-the-last-course-record) | Nothing to see in ordinary play. |
| [A far lamp flashed the whole scene bright for a few frames](Fixed-bugs-in-detail#a-far-lamp-flashed-the-whole-scene-bright-for-a-few-frames) | On Tholt-Y-Will the stage flashed lighter for a frame or two. |
| [A big picture was drawn in other colours than the game's own size](Fixed-bugs-in-detail#a-big-picture-was-drawn-in-other-colours-than-the-games-own-size) | With high-resolution textures, or a mod car with pictures larger than 256 x 256, the stage and the cars were not brightened as the stage asks, so they looked darker and stronger in colour than they should. |

## Saves, files and the installer

| Bug | What a player saw |
| --- | --- |
| [Damaged saved files were half read, or ended the game](Fixed-bugs-in-detail#damaged-saved-files-were-half-read-or-ended-the-game) | A file cut by a full disk or a crash showed a saved game with another file's tail, options half taken, or a game that would not start. |
| [Options lost when the game is closed by its window](Fixed-bugs-in-detail#options-lost-when-the-game-is-closed-by-its-window) | Closing the window lost every option and best time changed since the last save. |
| [Closing the window loses the session's records](Fixed-bugs-in-detail#closing-the-window-loses-the-sessions-records) | Best times and options changed since the start were gone if the game was closed with the window instead of "exit to Windows". |
| [A long folder name in the install record overruns the game's paths](Fixed-bugs-in-detail#a-long-folder-name-in-the-install-record-overruns-the-games-paths) | Not seen: an over-long folder name in the install record overwrote the data after it. |
| ["Remove all" leaves the game's folder behind](Fixed-bugs-in-detail#remove-all-leaves-the-games-folder-behind) | After choosing to remove everything, the game's folder was still there with a few files in it. |
| [The installer's folder walk reads past the path](Fixed-bugs-in-detail#the-installers-folder-walk-reads-past-the-path) | Nothing with the original; found when the Windows installer of this version stopped while copying. |
| [A computer named "andrew" could not set the best tyre-change time](Fixed-bugs-in-detail#a-computer-named-andrew-could-not-set-the-best-tyre-change-time) | On such a computer the fastest tyre changes could not be made, so the tyre-change record could not be beaten with a near-perfect press. |
| [The best times file left open, and a short write passed](Fixed-bugs-in-detail#the-best-times-file-left-open-and-a-short-write-passed) | Nothing visible. A file left open could keep the next save from opening it on some systems; a full disk lost the best times with no word. |
| [A saved game or set-up that could not be written kept its name in the list](Fixed-bugs-in-detail#a-saved-game-or-set-up-that-could-not-be-written-kept-its-name-in-the-list) | The list showed a saved game or set-up that was not there. |
| [A save code's question showed a slot with a game saved with mods as empty](Fixed-bugs-in-detail#a-save-codes-question-showed-a-slot-with-a-game-saved-with-mods-as-empty) | Taking in a save code replaced a game saved with mods without its name ever being shown: the question listed its slot as holding nothing. |
| [Auto-saved games with mods that change play kept one game and showed none](Fixed-bugs-in-detail#auto-saved-games-with-mods-that-change-play-kept-one-game-and-showed-none) | With a mod that changes play on, "auto-save progress" wrote every game over the same file, and the Auto page showed that row as empty. |
| [A save code part with a letter outside ASCII in its head ended the game](Fixed-bugs-in-detail#a-save-code-part-with-a-letter-outside-ascii-in-its-head-ended-the-game) | Showing the camera a QR code made to look like a part of a save code could end the game. |
| [Installing into the folder the game is installed from emptied every file](Fixed-bugs-in-detail#installing-into-the-folder-the-game-is-installed-from-emptied-every-file) | Typing `.` or the download folder's own path as the folder to install into left every game file there with no bytes, and the install said "Installed". |
| [A race stopped or moved by the debug window counted](Fixed-bugs-in-detail#a-race-stopped-or-moved-by-the-debug-window-counted) | A race frozen with Ctrl+F12, or in which "Go" put the car at a kept place, could set best times and records. It no longer counts, and the game says so. An arcade stage the computer drove no longer scores points either. |
| [A mod's new version started all its records again](Fixed-bugs-in-detail#a-mods-new-version-started-all-its-records-again) | One changed file of a mod threw away the best times of all its stages. Each stage now keeps its own while its course and rules are the same, and going back to the old version brings the others back. |
| [Installing into a folder with other files let the removal delete them](Fixed-bugs-in-detail#installing-into-a-folder-with-other-files-let-the-removal-delete-them) | A game installed into a folder that already held something else took all of it along when "Uninstall Rally" removed everything. The installer now takes an empty or new folder only. |
| [A names file with many long driver names ended the game as it started](Fixed-bugs-in-detail#a-names-file-with-many-long-driver-names-ended-the-game-as-it-started) | With a `var/name.cfg` naming more than about 130 drivers at the full 30 letters, the game ended at start-up. |

## Seen only with mods

Bugs of the original that its own stages never reach: a mod's longer course or new stage does.

| Bug | What a player saw |
| --- | --- |
| [Bends past the 12 500th checkpoint of a long course were graded from one place](Fixed-bugs-in-detail#bends-past-the-12-500th-checkpoint-of-a-long-course-were-graded-from-one-place) | Past that point the co-driver called bends a grade or two off. No stage of the game is that long; a connected rally is. |
| [A time trial on a mod's stage ended the whole game at its finish](Fixed-bugs-in-detail#a-time-trial-on-a-mods-stage-ended-the-whole-game-at-its-finish) | A time trial on a stage of a mod's rally ran to the finish, then the program ended. |
| [A stage with no pace notes could not be loaded](Fixed-bugs-in-detail#a-stage-with-no-pace-notes-could-not-be-loaded) | Loading a stage made with a road line or New stage could end the game. |
| [A long course's co-driver called wrong after its 1024th note](Fixed-bugs-in-detail#a-long-courses-co-driver-called-wrong-after-its-1024th-note) | In a connected rally the co-driver called notes at the wrong checkpoints. |
| [A car choice with a single car showed no car](Fixed-bugs-in-detail#a-car-choice-with-a-single-car-showed-no-car) | The car's name was there and the car was not. The game's own events all offer more cars; a mod's page to pick a car, or a category with one car, may not. |

## Never seen in play

Mistakes in the code that the game's own files never set off: a damaged or edited file could.

| Bug | What a player saw |
| --- | --- |
| [Text lookup with a bad string id reads anywhere](Fixed-bugs-in-detail#text-lookup-with-a-bad-string-id-reads-anywhere) | Nothing with the game's own text files, whose ids are all valid; a damaged or edited text file could show garbage text or crash the game. |
| [Logged floating-point numbers carry leftover digits](Fixed-bugs-in-detail#logged-floating-point-numbers-carry-leftover-digits) | Nothing on screen; some lines of the game's log (`var\logfile.txt`) show stray characters after a number. |
| [A PNG picture's first row read against stray memory](Fixed-bugs-in-detail#a-png-pictures-first-row-read-against-stray-memory) | A PNG whose first row is coded against the row above (filters Up, Average or Paeth) would show wrong colours in its first pixels, top left. |
| [A saved game chooses where a name is written](Fixed-bugs-in-detail#a-saved-game-chooses-where-a-name-is-written) | Not seen in normal play: a damaged saved game could overwrite other data. |
| [Some collision faces name an object that was never loaded](Fixed-bugs-in-detail#some-collision-faces-name-an-object-that-was-never-loaded) | Nothing in the original; the faces have no effect in play. |
| [Four tables read past their end](Fixed-bugs-in-detail#four-tables-read-past-their-end) | Nothing with the game's own data. |
| [Divisions by zero in the effects that left NaNs ("not a number")](Fixed-bugs-in-detail#divisions-by-zero-in-the-effects-that-left-nans-not-a-number) | Nothing. |
| [A gear outside the gearbox read past the HUD's sprite table](Fixed-bugs-in-detail#a-gear-outside-the-gearbox-read-past-the-huds-sprite-table) | Only with a replay file damaged or edited by hand. |
| [A large figure counted as "300 or more" in the value notice](Fixed-bugs-in-detail#a-large-figure-counted-as-300-or-more-in-the-value-notice) | Nothing seen. |
| [The camera's pitch jumped when already past its target](Fixed-bugs-in-detail#the-cameras-pitch-jumped-when-already-past-its-target) | Nothing seen. |
| [A physics setting of 0x80000000 went to the top of its range](Fixed-bugs-in-detail#a-physics-setting-of-0x80000000-went-to-the-top-of-its-range) | Only with a `ral.cfg` value of -2147483648 for a patch setting; nothing else reaches it. |
