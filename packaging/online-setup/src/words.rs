// SPDX-License-Identifier: GPL-3.0-or-later

//! What the window says, in the languages of the program.

pub struct Words {
    pub title: &'static str,
    pub asking: &'static str,
    /// `{v}`, `{n}` and `{all}`: the version, and how many megabytes are here.
    pub loading: &'static str,
    pub checking: &'static str,
    pub starting: &'static str,
    pub cancel: &'static str,
    pub again: &'static str,
    pub page: &'static str,
    pub close: &'static str,
    pub failed: &'static str,
    pub no_net: &'static str,
    pub damaged: &'static str,
    /// `{all}` megabytes.
    pub full: &'static str,
    pub not_started: &'static str,
}

const ENGLISH: Words = Words {
    title: "Fetching Wusel Engine",
    asking: "Looking for the newest version …",
    loading: "Version {v}: {n} of {all} MB",
    checking: "Checking the download …",
    starting: "The setup is starting …",
    cancel: "Cancel",
    again: "Try again",
    page: "Download page",
    close: "Close",
    failed: "That did not work",
    no_net: "The download cannot be reached. Is this computer connected to the internet? Maybe it works again in a few minutes.",
    damaged: "The file was damaged on its way, so it was thrown away. Try it once more.",
    full: "There is no room for it: {all} MB are needed on the disk with the temporary files.",
    not_started: "Windows did not let the setup start. Maybe a virus scanner has stopped it.",
};

const GERMAN: Words = Words {
    title: "Wusel Engine wird geholt",
    asking: "Welche Version ist die neueste? …",
    loading: "Version {v}: {n} von {all} MB",
    checking: "Der Download wird geprüft …",
    starting: "Das Setup startet …",
    cancel: "Abbrechen",
    again: "Noch einmal",
    page: "Zur Download-Seite",
    close: "Schließen",
    failed: "Das hat nicht geklappt",
    no_net: "Der Download ist nicht zu erreichen. Ist dieser Rechner mit dem Internet verbunden? Vielleicht geht es in ein paar Minuten wieder.",
    damaged: "Die Datei wurde unterwegs beschädigt und deshalb weggeworfen. Versuch es noch einmal.",
    full: "Dafür ist kein Platz: {all} MB werden auf dem Laufwerk mit den temporären Dateien gebraucht.",
    not_started: "Windows hat das Setup nicht starten lassen. Vielleicht hat es ein Virenscanner aufgehalten.",
};

const FRENCH: Words = Words {
    title: "Téléchargement de Wusel Engine",
    asking: "Recherche de la version la plus récente …",
    loading: "Version {v} : {n} sur {all} Mo",
    checking: "Vérification du téléchargement …",
    starting: "Le programme d’installation démarre …",
    cancel: "Annuler",
    again: "Réessayer",
    page: "Page de téléchargement",
    close: "Fermer",
    failed: "Cela n’a pas fonctionné",
    no_net: "Le téléchargement est inaccessible. Cet ordinateur est-il connecté à internet ? Cela marchera peut-être dans quelques minutes.",
    damaged: "Le fichier a été endommagé en route et donc jeté. Essayez encore une fois.",
    full: "Il n’y a pas assez de place : {all} Mo sont nécessaires sur le disque des fichiers temporaires.",
    not_started: "Windows n’a pas laissé démarrer le programme d’installation. Un antivirus l’a peut-être arrêté.",
};

const SPANISH: Words = Words {
    title: "Descargando Wusel Engine",
    asking: "Buscando la versión más nueva …",
    loading: "Versión {v}: {n} de {all} MB",
    checking: "Comprobando la descarga …",
    starting: "El instalador arranca …",
    cancel: "Cancelar",
    again: "Reintentar",
    page: "Página de descargas",
    close: "Cerrar",
    failed: "No ha funcionado",
    no_net: "No se puede llegar a la descarga. ¿Está este ordenador conectado a internet? Quizá funcione dentro de unos minutos.",
    damaged: "El archivo se dañó por el camino y se ha desechado. Inténtalo otra vez.",
    full: "No hay sitio: hacen falta {all} MB en el disco de los archivos temporales.",
    not_started: "Windows no ha dejado arrancar el instalador. Quizá lo ha detenido un antivirus.",
};

const RUSSIAN: Words = Words {
    title: "Загрузка Wusel Engine",
    asking: "Поиск новейшей версии …",
    loading: "Версия {v}: {n} из {all} МБ",
    checking: "Проверка загруженного файла …",
    starting: "Установщик запускается …",
    cancel: "Отмена",
    again: "Ещё раз",
    page: "Страница загрузки",
    close: "Закрыть",
    failed: "Не получилось",
    no_net: "Сервер загрузки недоступен. Подключён ли этот компьютер к интернету? Возможно, через несколько минут всё заработает.",
    damaged: "Файл повредился по пути и был удалён. Попробуйте ещё раз.",
    full: "Не хватает места: на диске с временными файлами нужно {all} МБ.",
    not_started: "Windows не дала запустить установщик. Возможно, его остановил антивирус.",
};

const CHINESE: Words = Words {
    title: "正在获取 Wusel Engine",
    asking: "正在查找最新版本……",
    loading: "版本 {v}：{n} / {all} MB",
    checking: "正在检查下载的文件……",
    starting: "安装程序正在启动……",
    cancel: "取消",
    again: "重试",
    page: "下载页面",
    close: "关闭",
    failed: "没有成功",
    no_net: "无法连接到下载服务器。这台电脑连接到互联网了吗？也许几分钟后就能恢复。",
    damaged: "文件在传输途中损坏，已被丢弃。请再试一次。",
    full: "空间不足：临时文件所在的磁盘需要 {all} MB。",
    not_started: "Windows 没有让安装程序启动。也许是杀毒软件阻止了它。",
};

const POLISH: Words = Words {
    title: "Pobieranie Wusel Engine",
    asking: "Szukanie najnowszej wersji …",
    loading: "Wersja {v}: {n} z {all} MB",
    checking: "Sprawdzanie pobranego pliku …",
    starting: "Instalator się uruchamia …",
    cancel: "Anuluj",
    again: "Spróbuj ponownie",
    page: "Strona pobierania",
    close: "Zamknij",
    failed: "To się nie udało",
    no_net: "Nie można połączyć się z serwerem pobierania. Czy ten komputer jest połączony z internetem? Może za kilka minut znów zadziała.",
    damaged: "Plik uszkodził się po drodze i został usunięty. Spróbuj jeszcze raz.",
    full: "Nie ma na to miejsca: na dysku z plikami tymczasowymi potrzeba {all} MB.",
    not_started: "Windows nie pozwolił uruchomić instalatora. Może zatrzymał go program antywirusowy.",
};

/// By the number Windows has for a language, whatever the country; English for all others.
pub fn of(language: u16) -> &'static Words {
    match language & 0x3ff {
        0x07 => &GERMAN,
        0x0c => &FRENCH,
        0x0a => &SPANISH,
        0x19 => &RUSSIAN,
        0x04 => &CHINESE,
        0x15 => &POLISH,
        _ => &ENGLISH,
    }
}

/// By its short name.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn by_code(name: &str) -> Option<&'static Words> {
    Some(match name.get(..2)? {
        "en" => &ENGLISH,
        "de" => &GERMAN,
        "fr" => &FRENCH,
        "es" => &SPANISH,
        "ru" => &RUSSIAN,
        "zh" => &CHINESE,
        "pl" => &POLISH,
        _ => return None,
    })
}

/// The megabytes of so many bytes, as Windows counts them.
pub fn megabytes(bytes: u64) -> u64 {
    bytes.div_ceil(1 << 20)
}

/// `loading`, filled in. Without a version nothing is said about it.
pub fn loading(w: &Words, version: &str, done: u64, all: u64) -> String {
    let text = if version.is_empty() { w.loading.split_once(['：', ':']).map_or(w.loading, |t| t.1.trim_start()) } else { w.loading };
    text.replace("{v}", version).replace("{n}", &megabytes(done).to_string()).replace("{all}", &megabytes(all).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seven_languages() {
        // Austria, Canada, Mexico, Russia, China, Taiwan, Poland, Japan
        let titles: Vec<_> = [0x0c07, 0x0c0c, 0x080a, 0x0419, 0x0804, 0x0404, 0x0415, 0x0411].map(|l| of(l).title).into();
        assert_eq!(titles, [GERMAN.title, FRENCH.title, SPANISH.title, RUSSIAN.title, CHINESE.title, CHINESE.title, POLISH.title, ENGLISH.title]);
    }

    #[test]
    fn filled_in() {
        for l in [0x07, 0x09, 0x0c, 0x0a, 0x19, 0x04, 0x15] {
            let w = of(l);
            let text = loading(w, "0.5.9", 3 << 20, (136 << 20) - 5);
            assert!(text.contains("0.5.9") && text.contains('3') && text.contains("136") && !text.contains('{'), "{text}");
            let text = loading(w, "", 3 << 20, 136 << 20);
            assert!(text.starts_with('3') && !text.contains('{'), "{text}");
            assert!(w.full.contains("{all}"));
        }
    }
}
