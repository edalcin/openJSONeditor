//! Embute no executável o ícone e os dados que o Windows mostra em Propriedades.

fn main() {
    let icone = "../../recursos/icone.ico";
    println!("cargo::rerun-if-changed={icone}");
    println!("cargo::rerun-if-changed=build.rs");
    let mut recursos = winresource::WindowsResource::new();
    // O gpui usa o ícone de número 1 na janela.
    recursos.set_icon_with_id(icone, "1");
    recursos.set("ProductName", "openJSONeditor");
    // Nome do aplicativo em "Abrir com" e no Gerenciador de Tarefas.
    recursos.set("FileDescription", "openJSONeditor");
    recursos.set("LegalCopyright", "Eduardo Dalcin");
    recursos.compile().expect("o rc.exe do SDK do Windows deve gerar os recursos");
}
