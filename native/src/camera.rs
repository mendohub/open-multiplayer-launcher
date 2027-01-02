//! Changes the cameras of the game: one in first person, the cinematic one left
//! out of the camera key, and another field of view.
//!
//! All of it is done in the memory of the game that has just been opened, and
//! only if its code is the known one (the 1.0 US). The addresses come from
//! gta-reversed: see docs/dev/game.md before changing any of them.
//!
//! The game keeps which camera was chosen in two numbers. On foot they go from 1
//! to 3, and in a vehicle from 0 to 5: 0 is the one on the bonnet, 5 the
//! cinematic one, and 4 is not used. First person is a new 4 on foot, and takes
//! the place of the 0 in a vehicle.

use std::arch::global_asm;
use std::process::Child;

use log::info;

use crate::constants::SAMP_DLL;
use crate::errors::*;
use crate::inject::{self, Patch};
use crate::pause_menu;

pub const LOWEST_FOV: i32 = 20;
pub const HIGHEST_FOV: i32 = 120;
/// The one of the game in almost every camera.
pub const DEFAULT_FOV: i32 = 70;
/// Some cameras open it more with the speed. Near 180 nothing can be drawn.
const FOV_LIMIT: f32 = 130.0;
/// From the bone of the head to the eyes, in meters.
const EYES_HEIGHT: f32 = 0.08;

/// Where the code of this file goes: the end of the code of the game, which is
/// empty, so no new memory that can be executed has to be made.
const SPACE: usize = 0x857480;
const SPACE_LEN: usize = pause_menu::SPACE - SPACE;
/// The values that go before the code: two numbers, and the addresses that it
/// needs for the command of SA-MP (`Commands`), or zeros.
const FOV_MAX: usize = SPACE;
const EYES: usize = SPACE + 4;
const INPUT: usize = SPACE + 8;
const ADD_COMMAND: usize = SPACE + 12;
const PRINT: usize = SPACE + 16;
const COMMAND: usize = SPACE + 20;
const CODE: usize = SPACE + 24;
/// What the code remembers, in the empty end of the data of the game: where the
/// player looks at inside a vehicle, in radians, when the mouse was moved, and
/// the last cameras that were not in first person, and where the sight was.
const YAW: usize = 0xcaff00;
const PITCH: usize = YAW + 4;
const MOUSE_TIME: usize = YAW + 8;
const LAST_ON_FOOT: usize = YAW + 12;
const LAST_IN_VEHICLE: usize = YAW + 16;
const OLD_SIGHT_X: usize = YAW + 20;
const OLD_SIGHT_Y: usize = YAW + 24;
/// The field of view, as what it multiplies the one of the game by and as a
/// number, and the commands of SA-MP that already have the one of this file.
const FOV_SCALE: usize = YAW + 28;
const FOV: usize = YAW + 32;
const COMMAND_ADDED: usize = YAW + 36;
/// The camera of the last frame, if it was one of the player in first person,
/// and where it looked at: three numbers.
const LAST_MODE: usize = YAW + 40;
const LAST_FRONT: usize = YAW + 44;
/// The number of the frame in which the camera already tilted the player.
const TILTED: usize = YAW + 56;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub first_person: bool,
    pub skip_cinematic: bool,
    /// With any of them, also the 70 of the game, SA-MP has the command `/fov`.
    pub fov: Option<i32>,
}

// Code that runs in the game. It cannot use anything of the launcher, and has to
// work at any address: it calls the game through a register.
global_asm!(
    ".globl _game_camera_start",
    "_game_camera_start:",
    // Tells if the camera is in first person: eax is 1 on foot, or to shoot from
    // a vehicle, 2 in a vehicle, and 0 if it is not. Changes ecx and edx.
    "2:",
    "movzx eax, byte ptr ds:[{active_camera}]",
    "imul eax, eax, {camera_len}",
    "movzx ecx, word ptr [eax + {cameras} + {mode}]",
    "mov edx, dword ptr [eax + {cameras} + {target}]",
    "xor eax, eax",
    "test edx, edx",
    "je 4f",
    "cmp ecx, {mode_bonnet}",
    "je 3f",
    "cmp ecx, {mode_on_foot}",
    "je 5f",
    "cmp ecx, {mode_aiming}",
    "je 5f",
    // Its target is also the player, and not the vehicle.
    "cmp ecx, {mode_aiming_in_vehicle}",
    "jne 4f",
    "5:",
    "cmp dword ptr ds:[{view_on_foot}], {first_person}",
    "jne 4f",
    "cmp edx, dword ptr ds:[{player}]",
    "jne 4f",
    "inc eax",
    "ret",
    "3:",
    "cmp dword ptr ds:[{view_in_vehicle}], 0",
    "jne 4f",
    "mov ecx, dword ptr ds:[{player}]",
    "test ecx, ecx",
    "je 4f",
    "cmp edx, dword ptr [ecx + {vehicle}]",
    "jne 4f",
    "mov al, 2",
    "4:",
    "ret",
    // Instead of the call that places the active camera, which is in ecx. It
    // places it, and then moves it to the eyes of the player.
    ".globl _game_camera_place",
    "_game_camera_place:",
    "push esi",
    "push edi",
    "mov esi, ecx",
    "mov edi, dword ptr ds:[{player}]",
    "call 60f",
    "call 2b",
    "call 54f",
    "cmp eax, 2",
    "jne 31f",
    // The game has another camera for the wheelies of the motorbikes.
    "mov edx, dword ptr [esi + {target}]",
    "cmp dword ptr [edx + {vehicle_class}], {motorbike}",
    "jne 30f",
    "and byte ptr [edx + {bike_flags}], 0x7f",
    "30:",
    // It looks ahead when it starts.
    "cmp byte ptr [esi + {is_new}], 0",
    "je 31f",
    "and dword ptr ds:[{yaw}], 0",
    "and dword ptr ds:[{pitch}], 0",
    "31:",
    "call 36f",
    "call 2b",
    "test eax, eax",
    "je 7f",
    "cmp eax, 2",
    "je 35f",
    "call 80f",
    "jmp 6f",
    "35:",
    // The bonnet camera hides the vehicle. Here it has to be seen from inside.
    // The game has already seated the player, or moved it while it gets in or
    // out: it must not be seated again.
    "mov byte ptr ds:[{hide_vehicle}], 0",
    "mov dword ptr [esi + {fov}], {default_fov}",
    "cmp dword ptr ds:[{last_mode}], {mode_aiming_in_vehicle}",
    "jne 37f",
    "call 84f",
    "37:",
    "call 40f",
    "call 50f",
    "6:",
    // The bones of this frame.
    "mov ecx, edi",
    "mov eax, {update_matrix}",
    "call eax",
    "mov ecx, edi",
    "mov eax, {update_frame}",
    "call eax",
    "call 75f",
    "mov ecx, edi",
    "mov eax, {update_bones}",
    "call eax",
    "or dword ptr [edi + {bone_flags}], {bones_ready}",
    "push 1",
    "push {head}",
    "lea eax, [esi + {source}]",
    "push eax",
    "mov ecx, edi",
    "mov eax, {bone_position}",
    "call eax",
    "fld dword ptr ds:[{eyes}]",
    "fmul dword ptr [esi + {up}]",
    "fadd dword ptr [esi + {source}]",
    "fstp dword ptr [esi + {source}]",
    "fld dword ptr ds:[{eyes}]",
    "fmul dword ptr [esi + {up} + 4]",
    "fadd dword ptr [esi + {source} + 4]",
    "fstp dword ptr [esi + {source} + 4]",
    "fld dword ptr ds:[{eyes}]",
    "fmul dword ptr [esi + {up} + 8]",
    "fadd dword ptr [esi + {source} + 8]",
    "fstp dword ptr [esi + {source} + 8]",
    "call 2b",
    "dec eax",
    "jne 8f",
    // The less it opens, the bigger the body of the player is seen. Below 90 the
    // eyes go up, and below 70 no more: they would be out of where it fits. The
    // number is 0 if it was not changed, which is a 70 too.
    "push 90",
    "pop eax",
    "sub eax, dword ptr ds:[{fov_number}]",
    "jle 9f",
    "cmp eax, 20",
    "jbe 10f",
    "push 20",
    "pop eax",
    "10:",
    "push eax",
    "fild dword ptr [esp]",
    "mov dword ptr [esp], {eyes_step}",
    "fmul dword ptr [esp]",
    "pop eax",
    "fadd dword ptr [esi + {source} + 8]",
    "fstp dword ptr [esi + {source} + 8]",
    "9:",
    "call 70f",
    "8:",
    // Nearer than the walls that the player can touch: with the 0.3 of the game
    // they could be seen through. Above 90 even nearer, as the corners of the
    // screen are farther than its center.
    "push {near}",
    "mov eax, dword ptr ds:[{fov_number}]",
    "sub eax, 90",
    "jle 12f",
    "push eax",
    "fild dword ptr [esp]",
    "mov dword ptr [esp], {near_step}",
    "fmul dword ptr [esp]",
    "pop eax",
    "fadd dword ptr [esp]",
    "fstp dword ptr [esp]",
    "12:",
    "push dword ptr ds:[{scene_camera}]",
    "mov eax, {set_near}",
    "call eax",
    "add esp, 8",
    "7:",
    "call 86f",
    "pop edi",
    "pop esi",
    "ret",
    // Lets the game place the camera.
    "36:",
    "call 2b",
    // To aim up and down, the game does not use the sensitivity of the user.
    // Here it has to be the same as to the sides.
    "push dword ptr ds:[{sensitivity_y}]",
    "cmp eax, 1",
    "jne 32f",
    "push {aim_ratio}",
    "fld dword ptr [esp]",
    "pop eax",
    "fmul dword ptr ds:[{sensitivity_x}]",
    "fstp dword ptr ds:[{sensitivity_y}]",
    "32:",
    "mov ecx, esi",
    "mov eax, {place_camera}",
    "call eax",
    "pop dword ptr ds:[{sensitivity_y}]",
    "ret",
    // When the player stops aiming, the game looks ahead again. In first person
    // it has to go on looking at the same place, so the new camera gets the
    // angles of the last one, and is placed again. Also when it starts to shoot
    // from a vehicle.
    "80:",
    "movzx eax, word ptr [esi + {mode}]",
    "mov ecx, dword ptr ds:[{last_mode}]",
    "cmp eax, {mode_on_foot}",
    "je 81f",
    "cmp eax, {mode_aiming_in_vehicle}",
    "jne 83f",
    "cmp ecx, {mode_bonnet}",
    "je 82f",
    "ret",
    "81:",
    "test ecx, ecx",
    "je 83f",
    "cmp ecx, {mode_on_foot}",
    "je 83f",
    "cmp ecx, {mode_bonnet}",
    "je 83f",
    "cmp ecx, {mode_aiming_in_vehicle}",
    "je 83f",
    "82:",
    "fld dword ptr ds:[{last_front} + 8]",
    "fld dword ptr ds:[{last_front}]",
    "fmul st(0), st(0)",
    "fld dword ptr ds:[{last_front} + 4]",
    "fmul st(0), st(0)",
    "faddp st(1), st(0)",
    "fsqrt",
    "fpatan",
    "fstp dword ptr [esi + {vertical}]",
    // This one goes from where it looks at to the camera.
    "fld dword ptr ds:[{last_front} + 4]",
    "fchs",
    "fld dword ptr ds:[{last_front}]",
    "fchs",
    "fpatan",
    "fstp dword ptr [esi + {horizontal}]",
    "call 36b",
    "83:",
    "ret",
    // The same when it stops shooting from a vehicle, with the two angles of
    // this file: how much it looks to the left, up and ahead of the vehicle.
    "84:",
    "mov edx, dword ptr [esi + {target}]",
    "mov edx, dword ptr [edx + {matrix}]",
    "test edx, edx",
    "je 83b",
    "mov ecx, edx",
    "call 85f",
    "fchs",
    "lea ecx, [edx + 0x10]",
    "call 85f",
    "lea ecx, [edx + 0x20]",
    "call 85f",
    "fld st(2)",
    "fmul st(0), st(0)",
    "fld st(2)",
    "fmul st(0), st(0)",
    "faddp st(1), st(0)",
    "fsqrt",
    "fpatan",
    "push {pitch_limit}",
    "fld dword ptr [esp]",
    "fxch st(1)",
    "call 45f",
    "fstp dword ptr ds:[{pitch}]",
    "fpatan",
    "mov dword ptr [esp], {yaw_limit}",
    "fld dword ptr [esp]",
    "fxch st(1)",
    "call 45f",
    "fstp dword ptr ds:[{yaw}]",
    "pop eax",
    "mov eax, dword ptr ds:[{time}]",
    "mov dword ptr ds:[{mouse_time}], eax",
    "ret",
    // How much of that axis, in ecx, there is in where it looked at.
    "85:",
    "fld dword ptr [ecx]",
    "fmul dword ptr ds:[{last_front}]",
    "fld dword ptr [ecx + 4]",
    "fmul dword ptr ds:[{last_front} + 4]",
    "faddp st(1), st(0)",
    "fld dword ptr [ecx + 8]",
    "fmul dword ptr ds:[{last_front} + 8]",
    "faddp st(1), st(0)",
    "ret",
    // Remembers this camera, also if it is the one of a weapon that the game
    // already shows in first person.
    "86:",
    "call 2b",
    "movzx edx, word ptr [esi + {mode}]",
    "test eax, eax",
    "jne 88f",
    "cmp dword ptr ds:[{view_on_foot}], {first_person}",
    "jne 87f",
    "cmp edi, dword ptr [esi + {target}]",
    "jne 87f",
    "cmp edx, {mode_sniper}",
    "je 88f",
    "cmp edx, {mode_rockets}",
    "je 88f",
    "cmp edx, {mode_guided_rockets}",
    "je 88f",
    "cmp edx, {mode_photos}",
    "je 88f",
    "87:",
    "xor edx, edx",
    "88:",
    "mov dword ptr ds:[{last_mode}], edx",
    "mov eax, dword ptr [esi + {front}]",
    "mov dword ptr ds:[{last_front}], eax",
    "mov eax, dword ptr [esi + {front} + 4]",
    "mov dword ptr ds:[{last_front} + 4], eax",
    "mov eax, dword ptr [esi + {front} + 8]",
    "mov dword ptr ds:[{last_front} + 8], eax",
    "ret",
    // The head goes forward when the player crouches, and can go through a wall.
    // If there is one between the player and a bit further than its eyes, they
    // go back to where the player fits.
    "70:",
    "mov eax, dword ptr [edi + {matrix}]",
    "test eax, eax",
    "je 73f",
    "sub esp, 24",
    "fld dword ptr [esi + {source}]",
    "fsub dword ptr [eax + {position}]",
    "fld dword ptr [esi + {source} + 4]",
    "fsub dword ptr [eax + {position} + 4]",
    "fld st(1)",
    "fmul st(0), st(0)",
    "fld st(1)",
    "fmul st(0), st(0)",
    "faddp st(1), st(0)",
    "fsqrt",
    // How far the eyes are, and how much in each axis.
    "fst dword ptr [esp + 12]",
    "mov dword ptr [esp], {eyes_reach}",
    "fld dword ptr [esp]",
    "fcomip st(0), st(1)",
    "jb 71f",
    "fstp st(0)",
    "fstp st(0)",
    "fstp st(0)",
    "jmp 72f",
    "71:",
    "mov dword ptr [esp], {wall_margin}",
    "fld st(0)",
    "fadd dword ptr [esp]",
    "fdivrp st(1), st(0)",
    "fxch st(1)",
    "fst dword ptr [esp + 20]",
    "fmul st(0), st(1)",
    "fadd dword ptr [eax + {position} + 4]",
    "fstp dword ptr [esp + 4]",
    "fxch st(1)",
    "fst dword ptr [esp + 16]",
    "fmulp st(1), st(0)",
    "fadd dword ptr [eax + {position}]",
    "fstp dword ptr [esp]",
    "mov ecx, dword ptr [esi + {source} + 8]",
    "mov dword ptr [esp + 8], ecx",
    "mov ecx, esp",
    "lea edx, [eax + {position}]",
    // Only buildings and objects.
    "push 0",
    "push 0",
    "push 0",
    "push 1",
    "push 0",
    "push 0",
    "push 1",
    "push ecx",
    "push edx",
    "mov eax, {is_clear}",
    "call eax",
    "add esp, 36",
    "test al, al",
    "jne 72f",
    "mov eax, dword ptr [edi + {matrix}]",
    "mov dword ptr [esp], {eyes_reach}",
    "fld dword ptr [esp]",
    "fdiv dword ptr [esp + 12]",
    "fld dword ptr [esp + 16]",
    "fmul st(0), st(1)",
    "fadd dword ptr [eax + {position}]",
    "fstp dword ptr [esi + {source}]",
    "fmul dword ptr [esp + 20]",
    "fadd dword ptr [eax + {position} + 4]",
    "fstp dword ptr [esi + {source} + 4]",
    "72:",
    "add esp, 24",
    "73:",
    "ret",
    // The game tilts the player on a slope, in the water and with a jetpack, but
    // only when it is about to draw it: the head would move away from the camera.
    // It is done here in the same way, and then not again in that frame.
    "75:",
    "mov eax, dword ptr ds:[{frame_number}]",
    "cmp eax, dword ptr ds:[{tilted}]",
    "je 79f",
    "mov dword ptr ds:[{tilted}], eax",
    "mov ecx, dword ptr [edi + {intelligence}]",
    "mov eax, {get_swim}",
    "call eax",
    "mov edx, {tilt_swim}",
    "test eax, eax",
    "jne 76f",
    "mov ecx, dword ptr [edi + {intelligence}]",
    "mov eax, {get_jetpack}",
    "call eax",
    "mov edx, {tilt_jetpack}",
    "test eax, eax",
    "je 77f",
    "76:",
    "mov ecx, eax",
    "push edi",
    "call edx",
    "jmp 78f",
    "77:",
    "mov ecx, dword ptr [edi + {intelligence}]",
    "mov eax, {get_in_air}",
    "call eax",
    "test eax, eax",
    "jne 78f",
    "test byte ptr [edi + {ik} + {ik_flags}], {on_slope}",
    "je 79f",
    "lea ecx, [edi + {ik}]",
    "mov eax, {tilt_slope}",
    "call eax",
    "78:",
    "and byte ptr [edi + {ik} + {ik_flags}], ~{on_slope}",
    "79:",
    "ret",
    // Instead of the start of that part of the game, for the pedestrian in ebp.
    ".globl _game_camera_tilt",
    "_game_camera_tilt:",
    "mov ecx, dword ptr [ebp + {intelligence}]",
    "mov edx, {tilt}",
    "cmp ebp, dword ptr ds:[{player}]",
    "jne 74f",
    "mov eax, dword ptr ds:[{frame_number}]",
    "cmp eax, dword ptr ds:[{tilted}]",
    "jne 74f",
    // What it jumps over.
    "push edi",
    "mov edx, {already_tilted}",
    "74:",
    "jmp edx",
    // Gets the game ready for the camera that eax tells, which it keeps.
    "54:",
    "test eax, eax",
    "je 55f",
    // The game goes from one camera to another little by little, by places that
    // are outside of the head. This is what it does when it has finished.
    "mov byte ptr ds:[{is_changing}], 0",
    "mov byte ptr ds:[{waits_change}], 0",
    "mov byte ptr ds:[{changes_angle}], 0",
    "cmp eax, 1",
    "jne 55f",
    // The sight is not in the center, to leave room for the player.
    "cmp dword ptr ds:[{old_sight_x}], 0",
    "jne 56f",
    "mov ecx, dword ptr ds:[{sight_x}]",
    "mov dword ptr ds:[{old_sight_x}], ecx",
    "mov ecx, dword ptr ds:[{sight_y}]",
    "mov dword ptr ds:[{old_sight_y}], ecx",
    "56:",
    "mov dword ptr ds:[{sight_x}], {center}",
    "mov dword ptr ds:[{sight_y}], {center}",
    "ret",
    "55:",
    "mov ecx, dword ptr ds:[{old_sight_x}]",
    "test ecx, ecx",
    "je 57f",
    "mov dword ptr ds:[{sight_x}], ecx",
    "mov ecx, dword ptr ds:[{old_sight_y}]",
    "mov dword ptr ds:[{sight_y}], ecx",
    "and dword ptr ds:[{old_sight_x}], 0",
    "57:",
    "ret",
    // Changes where the player looks at with the mouse, as much as on foot. The
    // game already has in these numbers the sensitivity and the inverted axis.
    "40:",
    "mov edx, dword ptr [esi + {target}]",
    "mov eax, dword ptr ds:[{mouse_x}]",
    "or eax, dword ptr ds:[{mouse_y}]",
    "add eax, eax",
    "je 43f",
    "cmp edi, dword ptr [edx + {driver}]",
    "jne 42f",
    // The mouse can also drive or, with another option, fly.
    "mov al, byte ptr ds:[{mouse_drives}]",
    "mov ecx, dword ptr [edx + {vehicle_subclass}]",
    "sub ecx, {helicopter}",
    "cmp ecx, 1",
    "ja 41f",
    "mov al, byte ptr ds:[{mouse_flies}]",
    "41:",
    "test al, al",
    "jne 43f",
    "42:",
    "mov eax, dword ptr ds:[{time}]",
    "mov dword ptr ds:[{mouse_time}], eax",
    "push {yaw_limit}",
    "push {yaw_speed}",
    "fld dword ptr [esp + 4]",
    "fld dword ptr ds:[{mouse_x}]",
    "fmul dword ptr [esp]",
    "fmul dword ptr ds:[{sensitivity_x}]",
    "fadd dword ptr ds:[{yaw}]",
    "call 45f",
    "fstp dword ptr ds:[{yaw}]",
    "mov dword ptr [esp + 4], {pitch_limit}",
    "mov dword ptr [esp], {pitch_speed}",
    "fld dword ptr [esp + 4]",
    "fld dword ptr ds:[{mouse_y}]",
    "fmul dword ptr [esp]",
    "fmul dword ptr ds:[{sensitivity_x}]",
    "fadd dword ptr ds:[{pitch}]",
    "call 45f",
    "fstp dword ptr ds:[{pitch}]",
    "add esp, 8",
    "ret",
    // Without the mouse, who drives looks ahead again after a while, as in the
    // other cameras.
    "43:",
    "cmp edi, dword ptr [edx + {driver}]",
    "jne 44f",
    "mov eax, dword ptr ds:[{time}]",
    "sub eax, dword ptr ds:[{mouse_time}]",
    "cmp eax, 1500",
    "jb 44f",
    "push {moving}",
    "fld dword ptr [edx + {speed}]",
    "fmul st(0), st(0)",
    "fld dword ptr [edx + {speed} + 4]",
    "fmul st(0), st(0)",
    "faddp st(1), st(0)",
    "fld dword ptr [esp]",
    "fcomip st(0), st(1)",
    "fstp st(0)",
    "pop eax",
    "ja 44f",
    // What is left of the angles after this frame.
    "push {return_speed}",
    "fld dword ptr ds:[{frame_time}]",
    "fmul dword ptr [esp]",
    "pop eax",
    "fld1",
    "faddp st(1), st(0)",
    "fld st(0)",
    "fmul dword ptr ds:[{yaw}]",
    "fstp dword ptr ds:[{yaw}]",
    "fmul dword ptr ds:[{pitch}]",
    "fstp dword ptr ds:[{pitch}]",
    "44:",
    "ret",
    // Keeps st(0) between st(1) and -st(1), and takes that one out.
    "45:",
    "fcomi st(0), st(1)",
    "fcmovnbe st(0), st(1)",
    "fxch st(1)",
    "fchs",
    "fxch st(1)",
    "fcomi st(0), st(1)",
    "fcmovb st(0), st(1)",
    "fstp st(1)",
    "ret",
    // Turns the camera that much, except with the keys to look at the sides or
    // behind.
    "50:",
    "test dword ptr [esi + {looks_around}], 0xffffff00",
    "jne 53f",
    // To the left: up x front.
    "sub esp, 12",
    "fld dword ptr [esi + {up} + 4]",
    "fmul dword ptr [esi + {front} + 8]",
    "fld dword ptr [esi + {up} + 8]",
    "fmul dword ptr [esi + {front} + 4]",
    "fchs",
    "faddp st(1), st(0)",
    "fstp dword ptr [esp]",
    "fld dword ptr [esi + {up} + 8]",
    "fmul dword ptr [esi + {front}]",
    "fld dword ptr [esi + {up}]",
    "fmul dword ptr [esi + {front} + 8]",
    "fchs",
    "faddp st(1), st(0)",
    "fstp dword ptr [esp + 4]",
    "fld dword ptr [esi + {up}]",
    "fmul dword ptr [esi + {front} + 4]",
    "fld dword ptr [esi + {up} + 4]",
    "fmul dword ptr [esi + {front}]",
    "fchs",
    "faddp st(1), st(0)",
    "fstp dword ptr [esp + 8]",
    // front = front * cos + left * sin
    "fld dword ptr ds:[{yaw}]",
    "fsincos",
    "mov ecx, 2",
    "51:",
    "fld dword ptr [esi + ecx * 4 + {front}]",
    "fmul st(0), st(1)",
    "fld dword ptr [esp + ecx * 4]",
    "fmul st(0), st(3)",
    "faddp st(1), st(0)",
    "fstp dword ptr [esi + ecx * 4 + {front}]",
    "dec ecx",
    "jns 51b",
    "fstp st(0)",
    "fstp st(0)",
    "add esp, 12",
    // front = front * cos + up * sin, and up = up * cos - front * sin
    "fld dword ptr ds:[{pitch}]",
    "fsincos",
    "mov ecx, 2",
    "52:",
    "fld dword ptr [esi + ecx * 4 + {front}]",
    "fmul st(0), st(1)",
    "fld dword ptr [esi + ecx * 4 + {up}]",
    "fmul st(0), st(3)",
    "faddp st(1), st(0)",
    "fld dword ptr [esi + ecx * 4 + {up}]",
    "fmul st(0), st(2)",
    "fld dword ptr [esi + ecx * 4 + {front}]",
    "fmul st(0), st(4)",
    "fchs",
    "faddp st(1), st(0)",
    "fstp dword ptr [esi + ecx * 4 + {up}]",
    "fstp dword ptr [esi + ecx * 4 + {front}]",
    "dec ecx",
    "jns 52b",
    "fstp st(0)",
    "fstp st(0)",
    "53:",
    "ret",
    // First person goes on when getting in a vehicle or out of it: the one in
    // use changes the other, which goes back to what it was without it.
    "60:",
    "mov edx, dword ptr [esi + {target}]",
    "test edx, edx",
    "je 65f",
    "mov al, byte ptr [edx + {entity_type}]",
    "and al, 7",
    "cmp al, {is_vehicle}",
    "je 62f",
    "cmp edx, edi",
    "jne 65f",
    "mov eax, dword ptr ds:[{view_on_foot}]",
    "cmp eax, {first_person}",
    "jne 61f",
    "and dword ptr ds:[{view_in_vehicle}], 0",
    "ret",
    "61:",
    "mov dword ptr ds:[{last_on_foot}], eax",
    "cmp dword ptr ds:[{view_in_vehicle}], 0",
    "jne 65f",
    "mov eax, dword ptr ds:[{last_in_vehicle}]",
    "test eax, eax",
    "jne 64f",
    "mov al, {middle}",
    "64:",
    "mov dword ptr ds:[{view_in_vehicle}], eax",
    "ret",
    "62:",
    "mov eax, dword ptr ds:[{view_in_vehicle}]",
    "test eax, eax",
    "jne 63f",
    "mov dword ptr ds:[{view_on_foot}], {first_person}",
    "ret",
    "63:",
    "mov dword ptr ds:[{last_in_vehicle}], eax",
    "cmp dword ptr ds:[{view_on_foot}], {first_person}",
    "jne 65f",
    "mov eax, dword ptr ds:[{last_on_foot}]",
    "test eax, eax",
    "jne 66f",
    "mov al, {middle}",
    "66:",
    "mov dword ptr ds:[{view_on_foot}], eax",
    "65:",
    "ret",
    // Instead of the call with which the game starts to control a pedestrian on
    // foot, in ecx. The player turns to where the camera looks at. If it moves,
    // or aims, the game changes it right after. Not when it cannot be controlled.
    ".globl _game_camera_turn",
    "_game_camera_turn:",
    "cmp ecx, dword ptr ds:[{player}]",
    "jne 70f",
    "cmp word ptr ds:[{no_control}], 0",
    "jne 70f",
    "push ecx",
    "call 2b",
    "pop ecx",
    "cmp eax, 1",
    "jne 70f",
    "movzx eax, byte ptr ds:[{active_camera}]",
    "imul eax, eax, {camera_len}",
    "fld dword ptr [eax + {cameras} + {front}]",
    "fchs",
    "fld dword ptr [eax + {cameras} + {front} + 4]",
    "fpatan",
    "fstp dword ptr [ecx + {wanted_heading}]",
    "70:",
    "mov eax, {set_move_state}",
    "jmp eax",
    // Instead of the start of the check for a player without a head (in ebp).
    ".globl _game_camera_head",
    "_game_camera_head:",
    "mov eax, dword ptr [ebp + {flags}]",
    "test ah, ah",
    "jns 8f",
    "cmp byte ptr [ebp + {lost_part}], 2",
    "je 9f",
    "8:",
    "cmp ebp, dword ptr ds:[{player}]",
    "jne 20f",
    "call 2b",
    "test eax, eax",
    "je 20f",
    "mov ecx, ebp",
    "mov edx, {head}",
    "call 90f",
    "20:",
    "mov eax, {keep_head}",
    "jmp eax",
    "9:",
    "mov eax, {hide_head}",
    "jmp eax",
    // Instead of the start of the function that calculates the bones of an
    // entity, in ecx. SA-MP calls it to place what the player wears, after the
    // game has hidden the head: then it has to be hidden again. Not when it is
    // the game who calls, as it uses them for its animations.
    ".globl _game_camera_bones",
    "_game_camera_bones:",
    "cmp dword ptr [esp], {end_of_game}",
    "jb 95f",
    "cmp ecx, dword ptr ds:[{player}]",
    "jne 95f",
    "push ecx",
    "call 2b",
    "pop ecx",
    "test eax, eax",
    "je 95f",
    "push ecx",
    "call 95f",
    "pop ecx",
    "mov edx, {neck}",
    "jmp 90f",
    "95:",
    "push esi",
    "mov esi, ecx",
    "mov eax, dword ptr [esi + {clump}]",
    "mov edx, {update_bones} + 6",
    "jmp edx",
    // Hides what is on the bones from the one in edx to the last one of the head,
    // of the pedestrian in ecx: without size, and inside of the chest. Some skins
    // have hair that is also on the chest, and with the head in its place, pieces
    // of it would be seen.
    "90:",
    "push ebx",
    "push esi",
    "push edi",
    "push ebp",
    "mov esi, edx",
    "mov eax, dword ptr [ecx + {clump}]",
    "test eax, eax",
    "je 93f",
    "push eax",
    "mov eax, {get_skeleton}",
    "call eax",
    "pop ecx",
    "test eax, eax",
    "je 93f",
    "mov ebx, eax",
    "push {chest}",
    "call 94f",
    "test eax, eax",
    "js 93f",
    "mov ebp, edi",
    "91:",
    "push esi",
    "call 94f",
    "test eax, eax",
    "js 92f",
    "xor eax, eax",
    "mov dword ptr [edi], eax",
    "mov dword ptr [edi + 4], eax",
    "mov dword ptr [edi + 8], eax",
    "mov dword ptr [edi + 0x10], eax",
    "mov dword ptr [edi + 0x14], eax",
    "mov dword ptr [edi + 0x18], eax",
    "mov dword ptr [edi + 0x20], eax",
    "mov dword ptr [edi + 0x24], eax",
    "mov dword ptr [edi + 0x28], eax",
    // It is not a normal one any more.
    "and dword ptr [edi + 0xc], 0xfffdfffc",
    "mov eax, dword ptr [ebp + {position}]",
    "mov dword ptr [edi + {position}], eax",
    "mov eax, dword ptr [ebp + {position} + 4]",
    "mov dword ptr [edi + {position} + 4], eax",
    "mov eax, dword ptr [ebp + {position} + 8]",
    "mov dword ptr [edi + {position} + 8], eax",
    "92:",
    "inc esi",
    "cmp esi, {jaw}",
    "jbe 91b",
    "93:",
    "pop ebp",
    "pop edi",
    "pop esi",
    "pop ebx",
    "ret",
    // The matrix of a bone of the skeleton in ebx, in edi, and its index in eax,
    // which is negative if there is not one.
    "94:",
    "push dword ptr [esp + 4]",
    "push ebx",
    "mov eax, {bone_index}",
    "call eax",
    "add esp, 8",
    "mov edi, eax",
    "shl edi, 6",
    "add edi, dword ptr [ebx + {bone_matrices}]",
    "ret 4",
    // Instead of the call that sets the field of view, which is its argument.
    // Only in the cameras that follow the player: not with a sniper rifle, nor
    // in the ones that the server places.
    ".globl _game_camera_fov",
    "_game_camera_fov:",
    // SA-MP does not have its commands until a while after the game starts.
    "mov eax, dword ptr ds:[{input}]",
    "test eax, eax",
    "je 24f",
    "mov ecx, dword ptr [eax]",
    "cmp ecx, dword ptr ds:[{command_added}]",
    "je 24f",
    "mov dword ptr ds:[{command_added}], ecx",
    "test ecx, ecx",
    "je 24f",
    "push dword ptr ds:[{command}]",
    // The call leaves the address of the text as an argument. Below too.
    "call 25f",
    ".asciz \"fov\"",
    "25:",
    "call dword ptr ds:[{add_command}]",
    "24:",
    "movzx eax, byte ptr ds:[{active_camera}]",
    "imul eax, eax, {camera_len}",
    "movzx eax, word ptr [eax + {cameras} + {mode}]",
    "cmp eax, {mode_on_foot}",
    "je 21f",
    "cmp eax, {mode_in_vehicle}",
    "je 21f",
    "cmp eax, {mode_bonnet}",
    "je 21f",
    "cmp eax, {mode_far_vehicle}",
    "je 21f",
    "cmp eax, {mode_in_boat}",
    "je 21f",
    "cmp eax, {mode_aiming}",
    "je 21f",
    "cmp eax, {mode_aiming_in_vehicle}",
    "jne 23f",
    "21:",
    "fld dword ptr [esp + 4]",
    "fmul dword ptr ds:[{fov_scale}]",
    "fcom dword ptr ds:[{fov_max}]",
    "fnstsw ax",
    "test ah, 0x41",
    "jne 22f",
    "fstp st(0)",
    "fld dword ptr ds:[{fov_max}]",
    "22:",
    "fstp dword ptr [esp + 4]",
    "23:",
    "mov eax, {set_fov}",
    "jmp eax",
    // What SA-MP calls with what is written after the command. It changes the
    // field of view if it is a valid number, and tells in the chat which one
    // there is.
    ".globl _game_camera_command",
    "_game_camera_command:",
    "push esi",
    "mov esi, dword ptr [esp + 8]",
    "xor eax, eax",
    "26:",
    "movzx ecx, byte ptr [esi]",
    "inc esi",
    "cmp ecx, 32",
    "je 26b",
    "27:",
    "sub ecx, 48",
    "cmp ecx, 9",
    "ja 28f",
    "imul eax, eax, 10",
    "add eax, ecx",
    "cmp eax, {highest_fov}",
    "ja 29f",
    "movzx ecx, byte ptr [esi]",
    "inc esi",
    "jmp 27b",
    // After the number there can only be the end or a space.
    "28:",
    "test ecx, ecx",
    "jns 29f",
    "add ecx, 48",
    "test ecx, 0xdf",
    "jne 29f",
    "cmp eax, {lowest_fov}",
    "jb 29f",
    "mov dword ptr ds:[{fov_number}], eax",
    "fild dword ptr ds:[{fov_number}]",
    "push {default_fov}",
    "fdiv dword ptr [esp]",
    "pop eax",
    "fstp dword ptr ds:[{fov_scale}]",
    "push dword ptr ds:[{fov_number}]",
    "call 32f",
    ".asciz \"FOV: %d\"",
    "29:",
    "push dword ptr ds:[{fov_number}]",
    "call 32f",
    ".asciz \"FOV: %d - /fov [20-120]\"",
    "32:",
    // The chat is next to the commands.
    "mov eax, dword ptr ds:[{input}]",
    "mov eax, dword ptr [eax - 4]",
    "test eax, eax",
    "je 33f",
    "push eax",
    "call dword ptr ds:[{print}]",
    "pop eax",
    "33:",
    "add esp, 8",
    "pop esi",
    "ret",
    ".globl _game_camera_end",
    "_game_camera_end:",
    // The three cameras of the game, and which one is in use.
    active_camera = const 0xb6f081,
    cameras = const 0xb6f19c,
    camera_len = const 0x238,
    mode = const 0xc,
    target = const 0x21c,
    is_new = const 0xa,
    looks_around = const 0x6,
    fov = const 0xb4,
    default_fov = const 0x428c0000, // 70
    front = const 0x190,
    source = const 0x19c,
    up = const 0x1b4,
    mode_in_vehicle = const 0x3,
    mode_on_foot = const 0x4,
    mode_bonnet = const 0x10,
    mode_far_vehicle = const 0x12,
    mode_in_boat = const 0x16,
    mode_aiming = const 0x35,
    mode_aiming_in_vehicle = const 0x37,
    mode_sniper = const 0x7,
    mode_rockets = const 0x8,
    mode_guided_rockets = const 0x33,
    mode_photos = const 0x2e,
    vertical = const 0xac,
    horizontal = const 0xbc,
    last_mode = const LAST_MODE,
    last_front = const LAST_FRONT,
    view_in_vehicle = const 0xb6f0dc,
    view_on_foot = const 0xb6f0f0,
    first_person = const FIRST_PERSON,
    hide_vehicle = const 0xb6ec20,
    // The player, and what is used of a pedestrian.
    player = const 0xb7cd98,
    flags = const 0x46c,
    bone_flags = const 0x474,
    bones_ready = const 0x400,
    vehicle = const 0x58c,
    lost_part = const 0x754,
    wanted_heading = const 0x55c,
    set_move_state = const 0x5dec00,
    no_control = const 0xb73566, // Of its keys.
    // Its vehicle.
    speed = const 0x44,
    driver = const 0x460,
    vehicle_class = const 0x590,
    vehicle_subclass = const 0x594,
    motorbike = const 9,
    helicopter = const 3, // The 4 is an airplane.
    bike_flags = const 0x614,
    // What the mouse does.
    mouse_x = const 0xb73424,
    mouse_y = const 0xb73428,
    sensitivity_x = const 0xb6ec1c,
    sensitivity_y = const 0xb6ec18,
    mouse_drives = const 0xc1cc02,
    mouse_flies = const 0xc1cc03,
    // In milliseconds, and in fiftieths of a second.
    time = const 0xb7cb84,
    frame_time = const 0xb7cb5c,
    yaw = const YAW,
    pitch = const PITCH,
    mouse_time = const MOUSE_TIME,
    // Of the change of camera, and where the sight is, from 0 to 1.
    is_changing = const 0xb6f080,
    waits_change = const 0xb6f077,
    changes_angle = const 0xb6f062,
    sight_x = const 0xb6ec14,
    sight_y = const 0xb6ec10,
    old_sight_x = const OLD_SIGHT_X,
    old_sight_y = const OLD_SIGHT_Y,
    center = const 0x3f000000, // 0.5
    last_on_foot = const LAST_ON_FOOT,
    last_in_vehicle = const LAST_IN_VEHICLE,
    middle = const 2, // The one of a new game, in both.
    entity_type = const 0x36,
    is_vehicle = const 2,
    yaw_speed = const 0xc00c0000u32, // -2.1875: the -2.5 of the game, by 70 / 80
    pitch_speed = const 0x400c0000, // The same, but the other axis is inverted.
    matrix = const 0x14,
    position = const 0x30,
    eyes_reach = const 0x3e19999a, // 0.15
    wall_margin = const 0x3e4ccccd, // 0.2
    is_clear = const 0x56a490, // CWorld::GetIsLineOfSightClear
    aim_ratio = const 0x3f200000, // 0.625: what it multiplies them by, 2.5 / 4
    yaw_limit = const 0x40200000, // 2.5
    pitch_limit = const 0x3f99999a, // 1.2
    moving = const 0x3c23d70a, // 0.01: 18 km/h, squared
    return_speed = const 0xbdcccccdu32, // -0.1
    // Bones. The ones between the head and the jaw are the eyebrows.
    chest = const 3,
    neck = const 4,
    head = const 5,
    jaw = const 8,
    clump = const 0x18,
    bone_matrices = const 0x8,
    // Functions.
    place_camera = const 0x526fc0,
    update_matrix = const 0x446f90,
    update_frame = const 0x532b00,
    update_bones = const 0x532b20,
    bone_position = const 0x5e4280,
    // What tilts a pedestrian, in CPed::PreRenderAfterTest.
    frame_number = const 0xb7cb4c,
    tilted = const TILTED,
    intelligence = const 0x47c,
    get_swim = const 0x601070,
    get_jetpack = const 0x601110,
    get_in_air = const 0x601150,
    tilt_swim = const 0x68a8e0, // CTaskSimpleSwim::ApplyRollAndPitch
    tilt_jetpack = const 0x67b720, // CTaskSimpleJetPack::ApplyRollAndPitch
    tilt_slope = const 0x5fe0e0, // CPedIK::PitchForSlope
    ik = const 0x50c,
    ik_flags = const 0x1c,
    on_slope = const 8,
    tilt = const 0x5e65ae,
    already_tilted = const 0x5e6658,
    get_skeleton = const 0x734a40, // GetAnimHierarchyFromSkinClump
    bone_index = const 0x7c51a0, // RpHAnimIDGetIndex
    hide_head = const 0x5e6e06,
    keep_head = const 0x5e6eaf,
    set_fov = const 0x6ff410,
    set_near = const 0x7ee1d0,
    scene_camera = const 0xc1703c,
    near = const 0x3dcccccd, // 0.1
    near_step = const 0xbab78034u32, // -0.0014, for each degree
    eyes_step = const 0x3ba3d70a, // 0.005
    eyes = const EYES,
    fov_scale = const FOV_SCALE,
    fov_number = const FOV,
    lowest_fov = const LOWEST_FOV,
    highest_fov = const HIGHEST_FOV,
    input = const INPUT,
    add_command = const ADD_COMMAND,
    print = const PRINT,
    command = const COMMAND,
    command_added = const COMMAND_ADDED,
    fov_max = const FOV_MAX,
    end_of_game = const SPACE + 0x1000,
);

const FIRST_PERSON: u8 = 4;
const CINEMATIC: u8 = 5;
/// The one from the farthest in a vehicle.
const FARTHEST: u8 = 3;

extern "C" {
    static game_camera_start: u8;
    static game_camera_place: u8;
    static game_camera_tilt: u8;
    static game_camera_turn: u8;
    static game_camera_head: u8;
    static game_camera_bones: u8;
    static game_camera_fov: u8;
    static game_camera_command: u8;
    static game_camera_end: u8;
}

/// The code above, as it is in the launcher.
fn code() -> &'static [u8] {
    // SAFETY: both labels are the limits of the same block of code, which is
    // part of the executable and never changes.
    unsafe {
        let start = &raw const game_camera_start;
        let len = (&raw const game_camera_end) as usize - start as usize;
        std::slice::from_raw_parts(start, len)
    }
}

/// Where that part of the code is in the game.
fn in_game(label: *const u8) -> usize {
    CODE + (label as usize - (&raw const game_camera_start) as usize)
}

/// A call (0xe8) or a jump (0xe9) from there to the code of this file, with
/// `len` bytes.
fn go(instruction: u8, from: usize, to: usize, len: usize) -> Vec<u8> {
    let mut bytes = vec![instruction];
    bytes.extend((to.wrapping_sub(from + 5) as u32).to_le_bytes());
    bytes.resize(len, 0x90);
    bytes
}

/// What is needed to add a command to SA-MP, from the start of its `samp.dll`.
/// They come from what the client does with its own `/pagesize`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Commands {
    /// Where it keeps its list of commands. The chat is 4 bytes before.
    input: usize,
    /// Adds one: a method of that list, with the name and the function.
    add: usize,
    /// Writes in the chat: a C function with the chat, a format, and its values.
    print: usize,
}

#[rustfmt::skip]
const COMMANDS: [Commands; 6] = [
    Commands { input: 0x21a0e8, add: 0x65ad0, print: 0x64520 }, // 0.3.7-R1
    Commands { input: 0x21a0f0, add: 0x65ba0, print: 0x645f0 }, // R2
    Commands { input: 0x26e8cc, add: 0x69000, print: 0x67970 }, // R3 and R3-1
    Commands { input: 0x26e9fc, add: 0x69730, print: 0x680b0 }, // R4
    Commands { input: 0x26eb84, add: 0x69770, print: 0x680f0 }, // R5
    Commands { input: 0x2aca14, add: 0x691b0, print: 0x67b60 }, // 0.3.DL
];
/// How both functions start, in every version.
const ADD_START: [u8; 16] = *b"\x57\x8b\xb9\xdc\x14\x00\x00\x81\xff\x90\x00\x00\x00\x7d\x49\x8b";
const PRINT_START: [u8; 16] = *b"\x55\x8b\xec\x83\xe4\xf8\x81\xec\x04\x02\x00\x00\x57\x33\xc0\xb9";

/// The ones of the SA-MP that `read` reads, if it is a known one.
fn commands(read: impl Fn(usize) -> Option<[u8; 16]>) -> Option<Commands> {
    COMMANDS.into_iter().find(|version| {
        read(version.add) == Some(ADD_START) && read(version.print) == Some(PRINT_START)
    })
}

/// The changes that those options need, in the order in which they are made.
/// `commands` are the ones of the SA-MP that is loaded, with their addresses.
fn patches(options: &Options, commands: Option<Commands>) -> Vec<Patch<'static>> {
    let mut patches = Vec::new();
    let mut change = |address, original: &'static [u8], replacement: Vec<u8>| {
        patches.push(Patch { address, original, replacement: replacement.into() });
    };

    if options.first_person || options.fov.is_some() {
        let commands = commands.map_or([0; 4], |commands| {
            let command = in_game(&raw const game_camera_command);
            [commands.input, commands.add, commands.print, command].map(|address| address as u32)
        });
        let numbers = [FOV_LIMIT.to_bits(), EYES_HEIGHT.to_bits()];
        let values = numbers.into_iter().chain(commands);
        let mut space: Vec<u8> = values.flat_map(u32::to_le_bytes).collect();
        space.extend(code());
        const EMPTY: [u8; SPACE_LEN] = [0; SPACE_LEN];
        change(SPACE, &EMPTY[..space.len()], space);
    }

    if let Some(fov) = options.fov {
        let fov = fov.clamp(LOWEST_FOV, HIGHEST_FOV);
        let scale = fov as f32 / DEFAULT_FOV as f32;
        let values = [scale.to_bits(), fov as u32];
        change(FOV_SCALE, &[0; 8], values.into_iter().flat_map(u32::to_le_bytes).collect());
        let call = in_game(&raw const game_camera_fov);
        change(0x52c976, &[0xe8, 0x95, 0x2a, 0x1d, 0x00], go(0xe8, 0x52c976, call, 5));
        // The game shows things from farther away the less it opens. It goes on
        // as with the one of the camera: [esp + 0x58].
        change(
            0x52c9df,
            &[0xd8, 0x35, 0x38, 0x50, 0x8d, 0x00],
            vec![0xd8, 0x74, 0x24, 0x58, 0x90, 0x90],
        );
        // Shots go to where the sight is with the field of view that is seen.
        change(
            0x51497d,
            &[0xd9, 0x84, 0x08, 0x28, 0x02, 0x00, 0x00],
            vec![0xd9, 0x05, 0x38, 0x50, 0x8d, 0x00, 0x90],
        );
    }

    if options.first_person {
        let place = in_game(&raw const game_camera_place);
        let tilt = in_game(&raw const game_camera_tilt);
        let turn = in_game(&raw const game_camera_turn);
        let head = in_game(&raw const game_camera_head);
        let bones = in_game(&raw const game_camera_bones);
        change(0x532b20, &[0x56, 0x8b, 0xf1, 0x8b, 0x46, 0x18], go(0xe9, 0x532b20, bones, 6));
        change(0x52b90a, &[0xe8, 0xb1, 0xb6, 0xff, 0xff], go(0xe8, 0x52b90a, place, 5));
        change(0x688872, &[0xe8, 0x89, 0x63, 0xf5, 0xff], go(0xe8, 0x688872, turn, 5));
        change(0x5e65a8, &[0x8b, 0x8d, 0x7c, 0x04, 0x00, 0x00], go(0xe9, 0x5e65a8, tilt, 6));
        change(0x5e6deb, &[0x8b, 0x85, 0x6c, 0x04, 0x00, 0x00], go(0xe9, 0x5e6deb, head, 6));
        // On foot: the last one, and the one before the first.
        change(0x528d99, &[3], vec![FIRST_PERSON]);
        change(0x528db9, &[3], vec![FIRST_PERSON]);
    }

    if options.skip_cinematic {
        change(0x5281f1, &[CINEMATIC], vec![FARTHEST]);
        change(0x528210, &[CINEMATIC], vec![FARTHEST]);
        // Sometimes the 0 cannot be used. There it goes to the 1 or, in the other
        // direction, to this plus 1.
        change(0x52825e, &[CINEMATIC - 1], vec![FARTHEST - 1]);
    }
    patches
}

/// Changes the cameras of a game that has just been opened, with its SA-MP
/// already loaded.
pub fn apply(game: &Child, options: &Options) -> Result<()> {
    let commands = inject::find_module(game, SAMP_DLL).and_then(|samp| {
        let start = samp as usize;
        let known = commands(|offset| inject::read(game, start + offset).ok())?;
        let Commands { input, add, print } = known;
        Some(Commands { input: start + input, add: start + add, print: start + print })
    });
    if options.fov.is_some() && commands.is_none() {
        info!("This {SAMP_DLL} is not a known one: it will not have the command /fov");
    }
    inject::apply_all(game, &patches(options, commands))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Options = Options { first_person: true, skip_cinematic: true, fov: Some(90) };
    const NONE: Options = Options { first_person: false, skip_cinematic: false, fov: None };

    #[test]
    fn changes_only_what_is_asked() {
        assert!(patches(&NONE, None).is_empty());
        assert_eq!(patches(&Options { skip_cinematic: true, ..NONE }, None).len(), 3);
        assert_eq!(patches(&Options { fov: Some(DEFAULT_FOV), ..NONE }, None).len(), 5);
        assert_eq!(patches(&Options { first_person: true, ..NONE }, None).len(), 8);
        // The code goes once, and before what jumps to it.
        let all = patches(&ALL, None);
        assert_eq!(all.len(), 15);
        assert_eq!(all.iter().filter(|patch| patch.address == SPACE).count(), 1);
        assert_eq!(all[0].address, SPACE);
    }

    #[test]
    fn fits_in_its_place() {
        assert!(CODE - SPACE + code().len() <= SPACE_LEN, "{} bytes", code().len());
        for patch in patches(&ALL, Some(COMMANDS[0])) {
            assert_eq!(patch.original.len(), patch.replacement.len(), "{:#x}", patch.address);
        }
    }

    #[test]
    fn jumps_to_its_code() {
        for (address, label) in [
            (0x52b90a, &raw const game_camera_place),
            (0x688872, &raw const game_camera_turn),
            (0x5e65a8, &raw const game_camera_tilt),
            (0x5e6deb, &raw const game_camera_head),
            (0x532b20, &raw const game_camera_bones),
            (0x52c976, &raw const game_camera_fov),
        ] {
            let patches = patches(&ALL, None);
            let patch = patches.iter().find(|patch| patch.address == address).unwrap();
            let offset = i32::from_le_bytes(patch.replacement[1..5].try_into().unwrap());
            let target = (address as i32 + 5 + offset) as usize;
            assert_eq!(target, in_game(label));
            assert!((CODE..SPACE + SPACE_LEN).contains(&target));
        }
    }

    #[test]
    fn keeps_the_field_of_view_in_its_limits() {
        for (fov, expected) in [(0, 20.0), (20, 20.0), (90, 90.0), (120, 120.0), (500, 120.0)] {
            let patches = patches(&Options { fov: Some(fov), ..NONE }, None);
            let values = &patches.iter().find(|patch| patch.address == FOV_SCALE).unwrap();
            let (scale, number) = values.replacement.split_at(4);
            let scale = f32::from_le_bytes(scale.try_into().unwrap());
            assert!((scale * DEFAULT_FOV as f32 - expected).abs() < 0.001, "{fov}");
            assert_eq!(i32::from_le_bytes(number.try_into().unwrap()), expected as i32);
        }
    }

    #[test]
    fn adds_the_command_only_to_a_known_samp() {
        for version in COMMANDS {
            let read = |address| match address {
                _ if address == version.add => Some(ADD_START),
                _ if address == version.print => Some(PRINT_START),
                _ => Some([0; 16]),
            };
            assert_eq!(commands(read), Some(version));
        }
        assert_eq!(commands(|_| Some(ADD_START)), None);
        assert_eq!(commands(|_| None), None);

        let values = |commands| {
            let space = patches(&ALL, commands).remove(0).replacement;
            let values = space[8..CODE - SPACE].chunks(4);
            values
                .map(|value| u32::from_le_bytes(value.try_into().unwrap()) as usize)
                .collect::<Vec<_>>()
        };
        assert_eq!(values(None), [0; 4]);
        let known = Commands { input: 1, add: 2, print: 3 };
        assert_eq!(values(Some(known)), [1, 2, 3, in_game(&raw const game_camera_command)]);
    }

    /// `SAMP_DLLS` is a folder with the `samp.dll` of each version, in folders.
    #[test]
    #[ignore = "needs every samp.dll"]
    fn knows_the_commands_of_samp() {
        for folder in std::fs::read_dir(std::env::var("SAMP_DLLS").unwrap()).unwrap() {
            let dll = folder.unwrap().path().join(SAMP_DLL);
            let Ok(dll) = std::fs::read(dll) else { continue };
            // Its code is at the same place in the file as in the memory.
            let read = |address: usize| dll.get(address..address + 16)?.try_into().ok();
            let known = commands(read).unwrap();
            // Its own commands use the same list, in `ecx`.
            let input = [&[0x8b, 0x0d], &(0x1000_0000 + known.input as u32).to_le_bytes()[..]];
            let uses = dll.windows(6).filter(|code| *code == input.concat()).count();
            assert!(uses > 50, "{uses}");
        }
    }

    /// `GTA_SA_EXE` is the path of an unpacked 1.0 US.
    #[test]
    #[ignore = "needs the game"]
    fn knows_the_code_of_the_game() {
        let exe = std::fs::read(std::env::var("GTA_SA_EXE").unwrap()).unwrap();
        for patch in patches(&ALL, None) {
            // The code is 0xc00 bytes sooner in the file, and its empty end is
            // not there, like the one of the data.
            let code = exe.get(patch.address - 0x400c00..).unwrap_or_default();
            let is_known =
                [SPACE, FOV_SCALE].contains(&patch.address) || code.starts_with(patch.original);
            assert!(is_known, "{:#x}", patch.address);
        }
    }

    /// Leaves it open. `CAMERA_FOV` is optional. If its folder has SA-MP, it is
    /// loaded too, but there is no server: only its chat can be tried.
    #[test]
    #[ignore = "opens the game"]
    fn opens_the_game_with_the_cameras() {
        let exe = std::path::PathBuf::from(std::env::var("GTA_SA_EXE").unwrap());
        let fov = std::env::var("CAMERA_FOV").map_or(DEFAULT_FOV, |fov| fov.parse().unwrap());
        let mut game = std::process::Command::new(&exe);
        // It would keep the output of the test open.
        game.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        let folder = exe.parent().unwrap();
        game.current_dir(folder);
        let samp = folder.join(SAMP_DLL);
        let game = if samp.is_file() {
            game.args(["-c", "-n", "Test", "-h", "127.0.0.1", "-p", "7777"]);
            inject::start(&mut game, &samp, |_, _| true).unwrap()
        } else {
            game.spawn().unwrap()
        };
        apply(&game, &Options { fov: Some(fov), ..ALL }).unwrap();
        println!("process {}", game.id());
    }
}
