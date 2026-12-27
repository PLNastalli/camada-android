//! Campo de texto de uma linha: digitação com acentos e IME, colar, selecionar tudo e mover o cursor.
use gpui::{canvas, div, prelude::*, px, rgb, Bounds, ClipboardItem, Context, CursorStyle, ElementInputHandler, EntityInputHandler, FocusHandle, KeyDownEvent, MouseButton, Pixels, Point, SharedString, UTF16Selection, Window};
use std::ops::Range;

pub struct Campo { pub texto: String, pub dica: SharedString, pub foco: FocusHandle, cursor: usize, tudo: bool, marca: Option<Range<usize>>, enter: Option<Box<dyn Fn(&str, &mut Window, &mut gpui::App)>> }
impl Campo {
    pub fn novo(dica: impl Into<SharedString>, cx: &mut Context<Self>) -> Self { Campo { texto: String::new(), dica: dica.into(), foco: cx.focus_handle(), cursor: 0, tudo: false, marca: None, enter: None } }
    pub fn ao_enter(mut self, f: impl Fn(&str, &mut Window, &mut gpui::App) + 'static) -> Self { self.enter = Some(Box::new(f)); self }
    pub fn limpar(&mut self, cx: &mut Context<Self>) { self.texto.clear(); self.cursor = 0; self.tudo = false; self.marca = None; cx.notify() }
    fn para8(&self, r: &Range<usize>) -> Range<usize> { let f = |n: usize| { let mut u = 0; for (i, c) in self.texto.char_indices() { if u >= n { return i } u += c.len_utf16() } self.texto.len() }; f(r.start)..f(r.end) }
    fn para16(&self, r: &Range<usize>) -> Range<usize> { let f = |n: usize| self.texto[..n].encode_utf16().count(); f(r.start)..f(r.end) }
    fn selecao(&self) -> Range<usize> { if self.tudo { 0..self.texto.len() } else { self.cursor..self.cursor } }
    fn trocar(&mut self, r: Range<usize>, t: &str, cx: &mut Context<Self>) { let t: String = t.chars().filter(|c| !c.is_control()).collect(); self.texto.replace_range(r.clone(), &t); self.cursor = r.start + t.len(); self.tudo = false; cx.notify() }
    fn tecla(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke; let ctrl = k.modifiers.control || k.modifiers.platform; let antes = self.texto[..self.cursor].char_indices().next_back().map_or(0, |c| c.0); let depois = self.cursor + self.texto[self.cursor..].chars().next().map_or(0, |c| c.len_utf8());
        match k.key.as_str() {
            "enter" => { if let Some(f) = self.enter.take() { let t = self.texto.clone(); cx.defer_in(w, move |s, w, cx| { f(&t, w, cx); s.enter = Some(f) }) } }
            "backspace" => { let r = if self.tudo { 0..self.texto.len() } else { antes..self.cursor }; self.trocar(r, "", cx) }
            "delete" => { let r = if self.tudo { 0..self.texto.len() } else { self.cursor..depois }; self.trocar(r, "", cx) }
            "left" => { self.cursor = if self.tudo { 0 } else { antes }; self.tudo = false } "right" => { self.cursor = if self.tudo { self.texto.len() } else { depois }; self.tudo = false }
            "home" => { self.cursor = 0; self.tudo = false } "end" => { self.cursor = self.texto.len(); self.tudo = false }
            "a" if ctrl => self.tudo = !self.texto.is_empty(), "v" if ctrl => if let Some(t) = cx.read_from_clipboard().and_then(|c| c.text()) { let r = self.selecao(); self.trocar(r, t.trim(), cx) },
            "c" | "x" if ctrl && self.tudo => { cx.write_to_clipboard(ClipboardItem::new_string(self.texto.clone())); if k.key == "x" { self.trocar(0..self.texto.len(), "", cx) } }
            _ => return }
        cx.stop_propagation(); cx.notify()
    }
}
impl EntityInputHandler for Campo {
    fn text_for_range(&mut self, r: Range<usize>, real: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> { let r = self.para8(&r); *real = Some(self.para16(&r)); Some(self.texto[r].into()) }
    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> { Some(UTF16Selection { range: self.para16(&self.selecao()), reversed: false }) }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> { self.marca.as_ref().map(|r| self.para16(r)) }
    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) { self.marca = None }
    fn replace_text_in_range(&mut self, r: Option<Range<usize>>, t: &str, _: &mut Window, cx: &mut Context<Self>) { let r = r.map(|r| self.para8(&r)).or(self.marca.take()).unwrap_or(self.selecao()); self.marca = None; self.trocar(r, t, cx) }
    fn replace_and_mark_text_in_range(&mut self, r: Option<Range<usize>>, t: &str, _: Option<Range<usize>>, _: &mut Window, cx: &mut Context<Self>) { let r = r.map(|r| self.para8(&r)).or(self.marca.take()).unwrap_or(self.selecao()); let i = r.start; self.trocar(r, t, cx); self.marca = (self.cursor > i).then_some(i..self.cursor) }
    fn bounds_for_range(&mut self, _: Range<usize>, b: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> { Some(b) }
    fn character_index_for_point(&mut self, _: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> { None }
}
impl Render for Campo {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let foco = self.foco.is_focused(w); let (a, b) = self.texto.split_at(self.cursor); let (h, e) = (self.foco.clone(), cx.entity()); let espaco = |t: &str| SharedString::from(t.replace(' ', "\u{a0}"));
        div().id("campo").key_context("Campo").track_focus(&self.foco).cursor(CursorStyle::IBeam).on_key_down(cx.listener(Self::tecla))
            .on_mouse_down(MouseButton::Left, cx.listener(|s, _, w, cx| { s.foco.focus(w, cx); s.tudo = false; s.cursor = s.texto.len(); cx.notify() }))
            .relative().flex().flex_1().items_center().h(px(40.)).overflow_hidden().text_size(px(15.))
            .child(canvas(|_, _, _| {}, move |b, _, w, cx| w.handle_input(&h, ElementInputHandler::new(b, e.clone()), cx)).absolute().size_full())
            .child(div().flex().items_center().when(self.tudo, |d| d.bg(rgb(0x3b4fd8))).child(espaco(a)).when(foco && !self.tudo, |d| d.child(div().w(px(1.5)).h(px(20.)).bg(rgb(0xffffff)))).child(espaco(b)))
            .when(self.texto.is_empty(), |d| d.child(div().text_color(rgb(0x8a8a92)).child(self.dica.clone())))
    }
}
