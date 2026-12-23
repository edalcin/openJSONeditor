//! Decodificação dos escapes de um texto já validado.

use std::borrow::Cow;

/// Valor dos quatro algarismos hexadecimais a partir de `inicio`.
pub(super) fn hexadecimal(bytes: &[u8], inicio: usize) -> Option<u32> {
    bytes
        .get(inicio..inicio + 4)?
        .iter()
        .try_fold(0, |valor, &byte| Some(valor * 16 + char::from(byte).to_digit(16)?))
}

/// Caracteres de um texto escrito entre aspas, um por vez.
///
/// O JSON permite metade de um par substituto, como `\ud800`, que não é um caractere: ela sai como
/// `Err`, com o seu código.
struct Escapes<'a> {
    resto: &'a str,
}

impl<'a> Escapes<'a> {
    fn novo(escrito: &'a str) -> Self {
        Self { resto: &escrito[1..escrito.len() - 1] }
    }
}

impl Iterator for Escapes<'_> {
    type Item = Result<char, u32>;

    fn next(&mut self) -> Option<Self::Item> {
        let mut caracteres = self.resto.chars();
        let caractere = caracteres.next()?;
        if caractere != '\\' {
            self.resto = caracteres.as_str();
            return Some(Ok(caractere));
        }
        let escape = caracteres.next()?;
        self.resto = caracteres.as_str();
        Some(match escape {
            'b' => Ok('\u{8}'),
            'f' => Ok('\u{c}'),
            'n' => Ok('\n'),
            'r' => Ok('\r'),
            't' => Ok('\t'),
            'u' => {
                let mut codigo = hexadecimal(self.resto.as_bytes(), 0)?;
                self.resto = &self.resto[4..];
                if (0xd800..0xdc00).contains(&codigo)
                    && self.resto.starts_with("\\u")
                    && let Some(baixo @ 0xdc00..0xe000) = hexadecimal(self.resto.as_bytes(), 2)
                {
                    codigo = 0x10000 + ((codigo - 0xd800) << 10) + (baixo - 0xdc00);
                    self.resto = &self.resto[6..];
                }
                char::from_u32(codigo).ok_or(codigo)
            }
            literal => Ok(literal),
        })
    }
}

/// Conteúdo de um texto já validado, sem as aspas e com os escapes decodificados, para exibir.
///
/// Decodifica só o que for lido. Metade de um par substituto vira `U+FFFD`.
pub fn caracteres(escrito: &str) -> impl Iterator<Item = char> {
    Escapes::novo(escrito).map(|caractere| caractere.unwrap_or(char::REPLACEMENT_CHARACTER))
}

/// Conteúdo de um texto já validado, para comparar.
///
/// O resultado são bytes porque metade de um par substituto não existe em UTF-8: ela é gravada como
/// se existisse, para não se confundir com outra.
pub(crate) fn sem_escapes(escrito: &str) -> Cow<'_, [u8]> {
    let conteudo = &escrito[1..escrito.len() - 1];
    if !conteudo.contains('\\') {
        return Cow::Borrowed(conteudo.as_bytes());
    }
    let mut saida = Vec::with_capacity(conteudo.len());
    for caractere in Escapes::novo(escrito) {
        match caractere {
            Ok(c) => saida.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
            Err(codigo) => saida.extend_from_slice(&[
                0xe0 | (codigo >> 12) as u8,
                0x80 | (codigo >> 6 & 0x3f) as u8,
                0x80 | (codigo & 0x3f) as u8,
            ]),
        }
    }
    Cow::Owned(saida)
}
