//! Cores escritas como no CSS, para a amostra ao lado do valor.

/// Tamanho além do qual um texto não é uma cor.
const TAMANHO_MAXIMO: usize = 64;

/// Vermelho, verde, azul e opacidade, de 0 a 1.
pub type Cor = [f32; 4];

/// Lê `#RGB`, `#RGBA`, `#RRGGBB`, `#RRGGBBAA`, `rgb()`, `rgba()`, `hsl()` ou `hsla()`.
///
/// O texto inteiro precisa ser a cor. Nomes como `red` não contam.
pub fn ler_cor(texto: &str) -> Option<Cor> {
    if texto.len() > TAMANHO_MAXIMO {
        return None;
    }
    if let Some(algarismos) = texto.strip_prefix('#') {
        return hexadecimal(algarismos);
    }
    let (funcao, argumentos) = texto.strip_suffix(')')?.split_once('(')?;
    let (componentes, opacidade) = separar(argumentos)?;
    let [a, b, c] = componentes;
    let [vermelho, verde, azul] = match funcao.to_ascii_lowercase().as_str() {
        "rgb" | "rgba" => [canal(a)?, canal(b)?, canal(c)?],
        "hsl" | "hsla" => {
            let matiz = numero(a.strip_suffix("deg").unwrap_or(a))?;
            de_hsl(matiz, porcentagem(b)?, porcentagem(c)?)
        }
        _ => return None,
    };
    let opacidade = match opacidade {
        Some(valor) if valor.ends_with('%') => porcentagem(valor)?,
        Some(valor) => numero(valor)?.clamp(0., 1.),
        None => 1.,
    };
    Some([vermelho, verde, azul, opacidade])
}

fn hexadecimal(algarismos: &str) -> Option<Cor> {
    let valores: Vec<u32> = algarismos.chars().map(|c| c.to_digit(16)).collect::<Option<_>>()?;
    let bytes: Vec<u32> = match valores.len() {
        3 | 4 => valores.iter().map(|valor| valor * 17).collect(),
        6 | 8 => valores.chunks(2).map(|par| par[0] * 16 + par[1]).collect(),
        _ => return None,
    };
    let canal = |indice: usize| bytes.get(indice).map_or(1., |&byte| byte as f32 / 255.);
    Some([canal(0), canal(1), canal(2), canal(3)])
}

/// Separa os três componentes e a opacidade, por vírgulas ou por espaços com `/`.
fn separar(argumentos: &str) -> Option<([&str; 3], Option<&str>)> {
    let partes: Vec<&str> = if argumentos.contains(',') {
        argumentos.split(',').map(str::trim).collect()
    } else {
        match argumentos.split_once('/') {
            Some((cores, opacidade)) => {
                let mut partes: Vec<&str> = cores.split_whitespace().collect();
                if partes.len() != 3 {
                    return None;
                }
                partes.push(opacidade.trim());
                partes
            }
            None => {
                let partes: Vec<&str> = argumentos.split_whitespace().collect();
                if partes.len() != 3 {
                    return None;
                }
                partes
            }
        }
    };
    match partes[..] {
        [a, b, c] => Some(([a, b, c], None)),
        [a, b, c, opacidade] => Some(([a, b, c], Some(opacidade))),
        _ => None,
    }
}

fn numero(texto: &str) -> Option<f32> {
    // O Rust também leria `inf` e `NaN`.
    let so_algarismos = texto.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'-'));
    so_algarismos.then(|| texto.parse().ok()).flatten()
}

fn porcentagem(texto: &str) -> Option<f32> {
    Some((numero(texto.strip_suffix('%')?)? / 100.).clamp(0., 1.))
}

fn canal(texto: &str) -> Option<f32> {
    if texto.ends_with('%') {
        return porcentagem(texto);
    }
    Some((numero(texto)? / 255.).clamp(0., 1.))
}

fn de_hsl(matiz: f32, saturacao: f32, luminosidade: f32) -> [f32; 3] {
    let amplitude = saturacao * luminosidade.min(1. - luminosidade);
    [0., 8., 4.].map(|deslocamento| {
        let k = (deslocamento + matiz / 30.).rem_euclid(12.);
        luminosidade - amplitude * (k - 3.).min(9. - k).clamp(-1., 1.)
    })
}
