//! La ayuda (`?`, o F1 donde se escribe) y el contador de las listas: iguales
//! en todas las apps de discada. Este archivo es el mismo en cada una; solo
//! cambian los pedazos que esa app no usa.

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::{Block, Clear, Widget};
use std::cell::Cell;

/// (la tecla, lo que hace)
pub type Keys = [(String, String)];

/// La tabla de una app, (tecla, español, inglés), en su idioma; la tecla puede
/// ir en los dos: «ratón|mouse».
pub fn rows(keys: &[(&str, &str, &str)], es: bool) -> Vec<(String, String)> {
    let word = |k: &str| match k.split_once('|') {
        Some((a, b)) => if es { a } else { b }.to_string(),
        None => k.to_string(),
    };
    keys.iter().map(|(k, a, b)| (word(k), if es { a } else { b }.to_string())).collect()
}

fn wrap(s: &str, w: usize) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in s.split(' ') {
        let last = out.last_mut().expect("siempre hay un renglón");
        let n = last.chars().count();
        if n > 0 && n + 1 + word.chars().count() > w {
            out.push(word.to_string());
        } else {
            if n > 0 {
                last.push(' ');
            }
            last.push_str(word);
        }
    }
    out
}

/// El ancho de la columna de las teclas, y los renglones: lo que no cabe en
/// `w` sigue abajo, alineado.
fn lines(keys: &Keys, w: u16) -> (usize, Vec<(&str, String)>) {
    let kw = keys.iter().map(|k| k.0.chars().count()).max().unwrap_or(0);
    let room = (w as usize).saturating_sub(kw + 2).max(8);
    let rows = keys.iter().flat_map(|(k, d)| wrap(d, room).into_iter().enumerate().map(move |(i, l)| (if i == 0 { k.as_str() } else { "" }, l)));
    (kw, rows.collect())
}

/// Lo que ocupa la tabla, si hay `w` × `h` para ella.
pub fn fit(keys: &Keys, w: u16, h: u16) -> (u16, u16) {
    let (kw, _) = lines(keys, w);
    let dw = keys.iter().map(|k| k.1.chars().count()).max().unwrap_or(0);
    let w = w.min((kw + 2 + dw) as u16);
    (w, h.min(lines(keys, w).1.len() as u16))
}

/// Los colores: la tecla, lo que hace, y lo apagado.
#[derive(Clone, Copy)]
pub struct Ink {
    pub key: Style,
    pub text: Style,
    pub dim: Style,
}

#[derive(Default)]
pub struct Help {
    pub open: bool,
    top: Cell<usize>,
    /// hasta dónde se puede recorrer (0: cabe entera) y cuánto se ve, del
    /// último dibujo
    max: Cell<usize>,
    page: Cell<usize>,
}

impl Help {
    pub fn show(&mut self) {
        self.open = true;
        self.top.set(0);
    }

    fn by(&self, d: isize) {
        self.top.set(self.top.get().saturating_add_signed(d).min(self.max.get()));
    }

    /// Una tecla con la ayuda abierta: si no cabe, las de moverse la
    /// recorren (`d`); cualquier otra la cierra.
    fn press(&mut self, d: Option<isize>) {
        match d {
            Some(d) if self.max.get() > 0 => self.by(d),
            _ => self.open = false,
        }
    }

    /// Las teclas en `r`. Regresa hasta cuál se ve y cuántos renglones son.
    pub fn paint(&self, buf: &mut Buffer, r: Rect, keys: &Keys, ink: Ink) -> (usize, usize) {
        let (kw, rows) = lines(keys, r.width);
        let h = r.height as usize;
        self.page.set(h.max(1));
        self.max.set(rows.len().saturating_sub(h));
        let top = self.top.get().min(self.max.get());
        self.top.set(top);
        for (i, (k, d)) in rows.iter().skip(top).take(h).enumerate() {
            let y = r.y + i as u16;
            buf.set_stringn(r.x, y, format!("{k:<kw$}"), r.width as usize, ink.key);
            let x = r.x + kw as u16 + 2;
            buf.set_stringn(x, y, d, r.right().saturating_sub(x) as usize, ink.text);
        }
        ((top + h).min(rows.len()), rows.len())
    }

    /// El panel entero en `r`, con su marco; si no cabe, dice por dónde va.
    pub fn boxed(&self, buf: &mut Buffer, r: Rect, frame: Block, keys: &Keys, ink: Ink) {
        Clear.render(r, buf);
        frame.render(r, buf);
        let inner = Rect { x: r.x + 2, y: r.y + 1, width: r.width.saturating_sub(4), height: r.height.saturating_sub(2) };
        let (last, n) = self.paint(buf, inner, keys, ink);
        if inner.height < n as u16 {
            count(buf, r, last, n, ink.dim);
        }
    }

    pub fn wheel(&self, d: isize) {
        self.by(d);
    }

    pub fn key(&mut self, k: KeyCode) {
        let page = self.page.get() as isize;
        self.press(match k {
            KeyCode::Down | KeyCode::Char('j') => Some(1),
            KeyCode::Up | KeyCode::Char('k') => Some(-1),
            KeyCode::PageDown => Some(page),
            KeyCode::PageUp => Some(-page),
            KeyCode::Home | KeyCode::Char('g') => Some(isize::MIN),
            KeyCode::End | KeyCode::Char('G') => Some(isize::MAX),
            _ => None,
        });
    }

    /// Encima de todo, en medio de la terminal. Regresa dónde quedó.
    pub fn draw(&self, f: &mut Frame, frame: Block, keys: &Keys, ink: Ink) -> Rect {
        let a = f.area();
        let (w, h) = fit(keys, a.width.saturating_sub(6), a.height.saturating_sub(4));
        let (w, h) = ((w + 4).min(a.width), (h + 2).min(a.height));
        let r = Rect { x: a.x + (a.width - w) / 2, y: a.y + (a.height - h) / 2, width: w, height: h };
        self.boxed(f.buffer_mut(), r, frame, keys, ink);
        r
    }
}

/// En qué parte de la lista vas, «3/44», en la esquina de arriba a la derecha
/// de su marco (`area`).
pub fn count(buf: &mut Buffer, area: Rect, at: usize, n: usize, st: Style) {
    let s = format!(" {}/{n} ", at.min(n));
    let w = s.chars().count() as u16;
    if area.height > 0 && area.width >= w + 4 {
        buf.set_string(area.right() - 1 - w, area.y, s, st);
    }
}

/// El aviso de la ayuda, siempre en la esquina de abajo a la derecha (aunque
/// lo demás no quepa). Regresa lo que queda libre a su izquierda, y el aviso,
/// para que se le pueda dar clic.
pub fn corner(f: &mut Frame, foot: Rect, key: &str, word: &str, ink: Ink) -> (Rect, Rect) {
    let w = (key.chars().count() + word.chars().count()) as u16 + 3;
    if foot.width < w + 12 {
        return (foot, Rect::default());
    }
    let hint = Rect { x: foot.right() - w, width: w, ..foot };
    let (x, _) = f.buffer_mut().set_stringn(hint.x, hint.y, format!(" {key} "), w as usize, ink.key);
    f.buffer_mut().set_stringn(x, hint.y, word, (hint.right() - x) as usize, ink.dim);
    (Rect { width: foot.width - w, ..foot }, hint)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn se_parte_se_recorre_y_se_cierra() {
        let keys = rows(&[("a", "uno dos tres cuatro", ""), ("bb", "cinco", "")], true);
        assert_eq!(fit(&keys, 80, 40), (23, 2));
        // angosta: «uno dos» / «tres» / «cuatro» / «cinco»
        assert_eq!(fit(&keys, 12, 40), (12, 4));
        let ink = Ink { key: Style::new(), text: Style::new(), dim: Style::new() };
        let r = Rect::new(0, 0, 12, 2);
        let mut buf = Buffer::empty(r);
        let mut h = Help::default();
        h.show();
        assert_eq!(h.paint(&mut buf, r, &keys, ink), (2, 4));
        h.press(Some(isize::MAX));
        assert_eq!(h.paint(&mut buf, r, &keys, ink), (4, 4));
        assert!(h.open && buf[(4, 1)].symbol() == "c");
        h.press(None);
        assert!(!h.open);
        // si cabe entera, cualquier tecla la cierra
        h.show();
        let r = Rect::new(0, 0, 12, 4);
        h.paint(&mut Buffer::empty(r), r, &keys, ink);
        h.press(Some(1));
        assert!(!h.open);
    }
}
