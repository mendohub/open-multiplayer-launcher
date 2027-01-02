# The code of the game

What the launcher changes in the memory of GTA San Andreas, and how to find out how something in the game works. For `camera.rs`, `screenshots.rs`, `pause_menu.rs`, the patches of `game.rs`, and anything similar.

## The reference: gta-reversed

[gta-reversed](https://github.com/gta-reversed/gta-reversed) is the code of the game written again in C++ by its community. Look there first. It tells:

- what each function does, and its address: `RH_ScopedInstall(Process, 0x527FA0)` in the `InjectHooks` of each class;
- the fields of each class, in its header (`Camera.h`, `Cam.h`, `Ped.h`...);
- the names of the states, such as `eCamMode`.

It is a reference to read. Nothing from it is copied in the launcher.

**It does not replace looking at the game:**

- It is for the 1.0 US, the one that SA-MP needs. In other versions every address is different.
- Some functions are not written there yet. Of the cameras, `CCamera::CamControl` is one: it has to be read in `gta_sa.exe` with a disassembler.
- It fixes errors of the game, and some names and fields are guesses.
- So each address and each original byte has to be checked in a real `gta_sa.exe`, and written in the patch.

## Rules for a change

1. It is made in memory, in `game::prepare`, which `inject::start` calls before the game runs its own code. Never in a file of the user. Only an executable that unpacks itself is changed when it is already running.
2. Each `Patch` has the original bytes. Changes that need each other go in one `inject::apply_all`: if one is not as expected, none is made, and the game opens without them.
3. The original protected `gta_sa.exe` is encrypted until it runs, so nothing matches there. SA-MP does not work with it either.
4. Check that `samp.dll` (every version) and `omp-client.dll` do not change the same place.
5. Code of our own goes in `global_asm!`, and is copied to the empty end of the code of the game (0x857480 to 0x858000, and the last 96 bytes are for `pause_menu.rs`). That way no new memory that can be executed is made, which antivirus programs watch. That memory cannot be written by the game: it is only for code and constants. What has to change goes in the empty end of its data (0xCAFF00).
6. Nothing that gives an advantage by seeing or doing what the server does not allow. And off by default, except the pause menu: the owner asked for it.

## The cameras

`camera.rs` has every address. The object is `TheCamera`, at 0xB6F028.

The camera key goes **down** through these numbers, and starts again from the highest:

| Number | In a vehicle (0xB6F0DC) | On foot (0xB6F0F0) |
|---|---|---|
| 5 | Cinematic | |
| 4 | Not used by the game | Does not exist in the game. **First person** |
| 3, 2, 1 | Far, middle, near | Far, middle, near |
| 0 | On the bonnet. Replaced by **first person** | |

So first person comes after the normal ones, and the cinematic one is left out by lowering the highest number.

What each part does:

| Part | Where | What for |
|---|---|---|
| `game_camera_place` | The only call to `CCam::Process` | Moves the camera to the head of the player once the game has placed it. It also gets the game ready to aim (see below), and in a vehicle it turns the camera with the mouse |
| `game_camera_turn` | `CTaskSimplePlayerOnFoot::ProcessPed` | On foot, the body turns to where the camera looks at. When the player moves or aims, the game changes it |
| `game_camera_head` | `CPed::PreRenderAfterTest` | Hides the head of the player, only in first person |
| `game_camera_bones` | The start of `CEntity::UpdateRpHAnim` | Hides it again when something that is not the game calculates the bones (see below) |
| `game_camera_tilt` | `CPed::PreRenderAfterTest` | The body of the player is tilted by the slope before the camera is placed, not after (see below) |
| `game_camera_fov` | The call to `CDraw::SetFOV` in `CCamera::Process` | The field of view, only in the cameras that follow the player |

To aim in first person, `game_camera_place` changes five things that the game does for the third person:

- It goes from one camera to another little by little, by places outside of the head. The change is ended at once, as the game does when it finishes (`CCamera::m_bTransitionState` and others).
- The sight is at 53% and 40% of the screen. It goes to the center (`m_f3rdPersonCHairMultX` and `Y`), where the shots also go, and back when first person ends. The server and other mods can change them, so the old ones are kept.
- The mouse moves the sight up and down with a fixed sensitivity. It is changed by the one of the user only while the game places the camera, so both axes are the same.
- When the player stops aiming, the game looks ahead again. In first person the new camera starts where the last one looked at, also after a sniper rifle, and when it starts or stops shooting from a vehicle. The game sets its own angles when a camera starts, so the camera is placed a second time in that frame.
- The head of a player that crouches can go through a wall. If there is one between the player and its eyes, the eyes stay closer to the body. Without this, it could be used to see through walls in a server.

To hide the head, its bones (also the ones of the jaw and the eyebrows) are left without size, inside of the chest. Not where the head is, which is what the game does with a lost one: some skins have hair that is partly on the head and partly on the chest, and pieces of it would be seen. The state of a lost head (`m_nBodypartToRemove`) is never set: with it, the game also throws blood.

SA-MP draws what a player wears (`SetPlayerAttachedObject`) by itself, and calculates the bones again just before, so the head would be back in its place. `game_camera_bones` hides it then too, with the neck, and what is on them is drawn without size. It looks at who calls: the game needs the real bones for its animations. What is attached to other bones is still seen. Hair that is almost only on the chest, like the one of the skin 201, is too.

The game tilts the body on a slope, in the water and with the jetpack when it is about to draw it, after the camera was placed. So the camera was in front of the body going up, and inside of it going down. Now the camera does it first, with the same functions, and `game_camera_tilt` skips it in that frame so it is not done twice.

With a field of view under 90 the body looks closer, so on foot the eyes go up a little, up to 0.1 m with 70 or less. Over 90, the camera starts to draw closer, so the edges of the body are not cut.

In a vehicle, the camera of the bonnet already turns with it, but cannot be moved. The code adds two angles to it, with the same sensitivity and inverted axis as on foot (`CCamera::m_fMouseAccelHorzntl` and `NewMouseControllerState`). For who drives, they go back to the front 1.5 seconds after the last movement of the mouse, if the vehicle moves. They are not changed while the mouse is used to drive or to fly.

The game places the player in its seat before the camera (`CPedIntelligence::ProcessAfterProcCol`), also while it gets in or out. Do not call `SetPedPositionInCar` again: it breaks the animation of getting out, and leaves the player on top of the vehicle.

First person goes on when the player gets in a vehicle or out of it, and so does leaving it: the camera in use changes the number of the other. `LAST_ON_FOOT` and `LAST_IN_VEHICLE` keep what each one was before.

To shoot from a vehicle as a passenger the game uses another camera (`MODE_AIMWEAPON_FROMCAR`), whose target is the player. It is treated as aiming on foot. How far it can turn is a limit of the game, the same as in third person.

With the option of the field of view, SA-MP also has the command `/fov`, which changes it until the game is closed. `game_camera_fov` adds it to its list of commands once it exists, as SA-MP does with `/pagesize`, so it never gets to the server. `game_camera_command` is what runs. `COMMANDS` has the addresses of each `samp.dll`, and they are only used if both functions start as expected. To find them for another version, look for what uses the text `pagesize`: the function that adds it, the list in `ecx`, and in its own function, the one that writes in the chat. `knows_the_commands_of_samp` checks them.

With another field of view, two more things change: the game calculates the distance at which it stops drawing from the original one, and the shots from the one that is seen, so they go where the sight is.

## The screenshots

With F8, SA-MP copies the screen, makes the `.png` and writes in the chat, and the game waits for all of it. It also never releases the picture, so each one takes memory until the game is closed.

`screenshots.rs` replaces the call that makes the `.png` (`D3DXSaveSurfaceToFile`). The code in the game only leaves the picture where the launcher can read it (`Shared`), and wakes it up with an event. The launcher reads it, makes the file, and tells the game that it can release it. What is left is the copy of the screen, which is done by the graphics card. The file is made at once and written later, in another thread: SA-MP gives each picture the first name that does not exist, so without its file two quick ones would have the same name. If the launcher is not open, SA-MP does it as always.

With the option of the three screenshots there are two more:

- **Only the chat** (`-chat.png`): SA-MP draws its chat in a transparent picture of its own. It is taken from there and cut to its text. There is none if the chat is hidden.
- **Without HUD nor chat** (`-clean.png`): from the next frame, at the start of `Render2dStuff` (0x53E230). At that point the world is already drawn, and nothing over it is. That function is only changed with this option.

The message of the chat is written by the same code, with the function of SA-MP, and the one of SA-MP is skipped. It continues in the next line, after a space or a folder, if it does not fit: that depends on the width of the game, the size of the letter and if the time is shown. The path starts in the folder of documents, because the whole one has the name of the user, and players publish these pictures.

The code goes in the empty end of the code of `samp.dll`. The version with the least has 848 bytes, and almost all of them are used: `the_code_fits_and_knows_its_data` checks it. For another version of SA-MP, add it to `VERSIONS`: look for what uses the text `Screenshot Taken`, and the call before it with the numbers 3 and 0 is the one.

## The loading screen

`NO_LOADING_SCREEN`, in `game.rs`, takes out what draws the screen and waits for it, and `omp_client.rs` does the same with the one of the plugin. What ends the screen has to stay.

One wait is needed. The state of the game (0xC8D4C0) goes to 7, its main menu, and a thread of SA-MP that looks at it every few milliseconds puts an 8, which starts the game, and closes the menu. In the original, the screen takes so long there that the menu never opens. Without it, the menu could open first and pause the game: SA-MP closes the menu, but not the pause, and the game was left black and paused. It depended on which of the two was faster. So `WAIT_FOR_SAMP` waits there until the game no longer has to open its menu (0xBA677B), the last thing that SA-MP writes, for a second at most.

To check it, look at 0xB7CB49 (the pause) when the state is 9, in several starts: once is not enough.

## The pause menu

The game keeps its menus in a table (0x8CE008): 44 of them, with 0xE2 bytes each, a name, and 12 options of 18 bytes. `pause_menu.rs` changes three things in it, before `omp-client.dll` is loaded, because the plugin copies the table and makes the game use its copy. ModLoader also moves the table, as soon as the game starts to run. The change has to go first, or the original menu would be seen some of the times. The address of the table is read from the code of the game (`ITEMS_ADDRESS`), in case it was already moved:

- the options of the pause menu (41), with `RECONNECT` among them;
- in the map (5), the options (33) and the question before quitting (35), which option is selected again when the player goes back;
- the names of the texts. The game looks for each one in its own file, in its own language. A name that starts with 1 has the place of a text of `client_texts::pause_menu` instead, and the four calls that look for them go first through `TEXT_CODE`. What is inside of the map and the options is still in the language of the game.

The fonts of the game have their own numbers for the letters that are not in English (`menu_letter`), and they do not have `ã` nor `õ`.

To reconnect, `omp-client.dll` already has a function, which it only uses when the launcher of open.mp asks for it. `connect` finds it once the plugin is loaded, checks its code, and makes the new option call it. Without the plugin, or with another build of it, the option is not in the menu.

That function alone fails about half of the times with a player that has already spawned. While the connection is opened, the player gets damage from a fall, SA-MP sends it too soon, and the server ignores that player. So `PROTECT_CODE` first gives the player the protection that SA-MP itself gives until the first spawn (`CPhysical::m_nPhysicalFlags`, 0xFC0000). SA-MP takes it away when the player spawns.

## Trying it

`knows_the_code_of_the_game` and `knows_the_menu_of_the_game` compare the original bytes with a `gta_sa.exe`. `opens_the_game_with_the_cameras` opens the game with all the options, and with SA-MP if its folder has it, but without a server. Both need `GTA_SA_EXE`.

Use **a copy** of a game, never the one of the user. In the copy of `gta_sa.exe`, replace `GTA San Andreas User Files` with another text of the same length, so it does not touch the settings and saved games in Documents.
