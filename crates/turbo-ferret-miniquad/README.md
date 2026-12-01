# turbo-ferret-miniquad

Turbo Ferret is a Rust port of Turbo Badger by Emil Segerås (https://github.com/fruxo/turbobadger). It is not the original software, and it is not endorsed by its author.

Part of the Turbo Ferret workspace; see the repository README. Licensed under zlib; Turbo Badger's notice is in `NOTICE`.

## Known limits (miniquad 0.4.11)

- **Deleting textures.** miniquad's `delete_texture` leaves the texture in its
  binding cache. The renderer leaves its own white texture bound after every
  submission, so its bitmaps are never cached when deleted. A host that deletes
  one of its own textures while it is bound on unit 0 should bind another one (or
  end the frame) before the UI creates bitmaps in the same frame.
- **Texture size.** miniquad does not report the GPU's largest texture. Bitmaps
  above it (WebGL and some GLES devices allow 4096) draw black; keep images and
  glyph pages below it.
- **Metal.** miniquad flips scissor rects with the window's height, so the
  viewport given to the renderer must be the window's size there.
- **The web.** The browser fills miniquad's clipboard in its `paste` event, after
  the key event that pastes, so Ctrl+V pastes what was copied before. Key events
  carry no Cmd modifier.
