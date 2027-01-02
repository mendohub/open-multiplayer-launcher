# The code of the game

What the launcher changes in the memory of GTA San Andreas, and how to find out how something in the game works. For `camera.rs`, the patches of `game.rs`, and anything similar.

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

1. It is made in memory, after `inject::start` and before the game runs its own code. Never in a file of the user.
2. Each `Patch` has the original bytes. Changes that need each other go in one `inject::apply_all`: if one is not as expected, none is made, and the game opens without them.
3. The original protected `gta_sa.exe` is encrypted until it runs, so nothing matches there. SA-MP does not work with it either.
4. Check that `samp.dll` (every version) and `omp-client.dll` do not change the same place.
5. Code of our own goes in `global_asm!`, and is copied to the empty end of the code of the game (0x857480 to 0x858000). That way no new memory that can be executed is made, which antivirus programs watch. That memory cannot be written by the game: it is only for code and constants. What has to change goes in the empty end of its data (0xCAFF00).
6. Nothing that gives an advantage by seeing or doing what the server does not allow. And off by default.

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
| `game_camera_head` | `CPed::PreRenderAfterTest` | Hides the head of the player, only in first person, in the same way in which the game hides a lost one |
| `game_camera_fov` | The call to `CDraw::SetFOV` in `CCamera::Process` | The field of view, only in the cameras that follow the player |

To aim in first person, `game_camera_place` changes five things that the game does for the third person:

- It goes from one camera to another little by little, by places outside of the head. The change is ended at once, as the game does when it finishes (`CCamera::m_bTransitionState` and others).
- The sight is at 53% and 40% of the screen. It goes to the center (`m_f3rdPersonCHairMultX` and `Y`), where the shots also go, and back when first person ends. The server and other mods can change them, so the old ones are kept.
- The mouse moves the sight up and down with a fixed sensitivity. It is changed by the one of the user only while the game places the camera, so both axes are the same.
- When the player stops aiming, the game looks ahead again. In first person the new camera starts where the last one looked at, also after a sniper rifle, and when it starts or stops shooting from a vehicle. The game sets its own angles when a camera starts, so the camera is placed a second time in that frame.
- The head of a player that crouches can go through a wall. If there is one between the player and its eyes, the eyes stay closer to the body. Without this, it could be used to see through walls in a server.

In a vehicle, the camera of the bonnet already turns with it, but cannot be moved. The code adds two angles to it, with the same sensitivity and inverted axis as on foot (`CCamera::m_fMouseAccelHorzntl` and `NewMouseControllerState`). For who drives, they go back to the front 1.5 seconds after the last movement of the mouse, if the vehicle moves. They are not changed while the mouse is used to drive or to fly.

The game places the player in its seat before the camera (`CPedIntelligence::ProcessAfterProcCol`), also while it gets in or out. Do not call `SetPedPositionInCar` again: it breaks the animation of getting out, and leaves the player on top of the vehicle.

First person goes on when the player gets in a vehicle or out of it, and so does leaving it: the camera in use changes the number of the other. `LAST_ON_FOOT` and `LAST_IN_VEHICLE` keep what each one was before.

To shoot from a vehicle as a passenger the game uses another camera (`MODE_AIMWEAPON_FROMCAR`), whose target is the player. It is treated as aiming on foot. How far it can turn is a limit of the game, the same as in third person.

With the option of the field of view, SA-MP also has the command `/fov`, which changes it until the game is closed. `game_camera_fov` adds it to its list of commands once it exists, as SA-MP does with `/pagesize`, so it never gets to the server. `game_camera_command` is what runs. `COMMANDS` has the addresses of each `samp.dll`, and they are only used if both functions start as expected. To find them for another version, look for what uses the text `pagesize`: the function that adds it, the list in `ecx`, and in its own function, the one that writes in the chat. `knows_the_commands_of_samp` checks them.

With another field of view, two more things change: the game calculates the distance at which it stops drawing from the original one, and the shots from the one that is seen, so they go where the sight is.

## Trying it

`knows_the_code_of_the_game` compares the original bytes with a `gta_sa.exe`. `opens_the_game_with_the_cameras` opens the game with all the options, and with SA-MP if its folder has it, but without a server. Both need `GTA_SA_EXE`.

Use **a copy** of a game, never the one of the user. In the copy of `gta_sa.exe`, replace `GTA San Andreas User Files` with another text of the same length, so it does not touch the settings and saved games in Documents.
