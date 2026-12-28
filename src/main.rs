//! Desktop entry point. Macroquad is used only to open a window, collect input
//! and present the software-rendered 640x360 framebuffer scaled to the window.

use macroquad::prelude::*;
use wasteland_keys::canvas::{SCREEN_H, SCREEN_W};
use wasteland_keys::game::{Game, Input};
use wasteland_keys::ui;

fn window_conf() -> Conf {
    Conf {
        window_title: "Wasteland Keys".to_owned(),
        window_width: 1280,
        window_height: 720,
        window_resizable: true,
        high_dpi: false,
        fullscreen: false,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut game = Game::new();
    let initial = game.canvas.to_rgba_bytes();
    let texture = Texture2D::from_rgba8(SCREEN_W as u16, SCREEN_H as u16, &initial);
    texture.set_filter(FilterMode::Nearest);
    let mut grabbed = false;
    let mut fullscreen = false;

    loop {
        if is_key_pressed(KeyCode::F11) {
            fullscreen = !fullscreen;
            set_fullscreen(fullscreen);
        }
        let md = if grabbed { mouse_delta_position() } else { vec2(0.0, 0.0) };
        let input = Input {
            down_w: is_key_down(KeyCode::W),
            down_a: is_key_down(KeyCode::A),
            down_s: is_key_down(KeyCode::S),
            down_d: is_key_down(KeyCode::D),
            down_left: is_key_down(KeyCode::Left),
            down_right: is_key_down(KeyCode::Right),
            down_up: is_key_down(KeyCode::Up),
            down_down: is_key_down(KeyCode::Down),
            down_shift: is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift),
            pressed_w: is_key_pressed(KeyCode::W),
            pressed_a: is_key_pressed(KeyCode::A),
            pressed_s: is_key_pressed(KeyCode::S),
            pressed_d: is_key_pressed(KeyCode::D),
            pressed_left: is_key_pressed(KeyCode::Left),
            pressed_right: is_key_pressed(KeyCode::Right),
            pressed_up: is_key_pressed(KeyCode::Up),
            pressed_down: is_key_pressed(KeyCode::Down),
            pressed_enter: is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter),
            pressed_space: is_key_pressed(KeyCode::Space),
            pressed_escape: is_key_pressed(KeyCode::Escape),
            pressed_tab: is_key_pressed(KeyCode::Tab),
            pressed_e: is_key_pressed(KeyCode::E),
            pressed_q: is_key_pressed(KeyCode::Q),
            pressed_r: is_key_pressed(KeyCode::R),
            pressed_h: is_key_pressed(KeyCode::H),
            pressed_lmb: is_mouse_button_pressed(MouseButton::Left),
            pressed_f11: is_key_pressed(KeyCode::F11),
            pressed_1: is_key_pressed(KeyCode::Key1),
            pressed_2: is_key_pressed(KeyCode::Key2),
            pressed_3: is_key_pressed(KeyCode::Key3),
            pressed_4: is_key_pressed(KeyCode::Key4),
            pressed_5: is_key_pressed(KeyCode::Key5),
            mouse_dx: md.x.clamp(-90.0, 90.0),
            mouse_dy: md.y.clamp(-90.0, 90.0),
        };

        let dt = get_frame_time().clamp(0.0, 0.05);
        game.update(&input, dt);

        let want_grab = game.wants_pointer_lock();
        if want_grab != grabbed {
            grabbed = want_grab;
            set_cursor_grab(grabbed);
            show_mouse(!grabbed);
        }

        ui::render(&mut game);
        let bytes = game.canvas.to_rgba_bytes();
        texture.update_from_bytes(SCREEN_W as u32, SCREEN_H as u32, &bytes);

        clear_background(BLACK);
        let sw = screen_width();
        let sh = screen_height();
        let scale = (sw / SCREEN_W as f32).min(sh / SCREEN_H as f32);
        let dw = SCREEN_W as f32 * scale;
        let dh = SCREEN_H as f32 * scale;
        draw_texture_ex(
            &texture,
            ((sw - dw) * 0.5).floor(),
            ((sh - dh) * 0.5).floor(),
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(dw, dh)),
                ..Default::default()
            },
        );

        next_frame().await;

        if game.quit_requested {
            break;
        }
    }
}
