// SPDX-License-Identifier: GPL-3.0-or-later

//! What the games have in common, by names that hold in all of them, with their texts: buildings
//! and goods. Computer players that people make and scripts ([`crate::script`]) use the same
//! ones.
//!
//! **Names are for ever**: they are in files, savegames, chats and replays.

use crate::GameId;
use wusel_s2::data::{BuildingType, Good};

/// One text in every language, in the order of [`LANGUAGES`].
pub type Text = [&'static str; 7];

pub const LANGUAGES: [&str; 7] = ["en", "de", "es", "fr", "ru", "zh-Hans", "pl"];

/// A text in a language such as `de`, `de-AT` or `zh`; English for all others.
pub fn say(text: &Text, language: &str) -> &'static str {
    let short = |l: &str| l.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase();
    let at = LANGUAGES.iter().position(|l| l.eq_ignore_ascii_case(language)).or_else(|| LANGUAGES.iter().position(|l| short(l) == short(language)));
    text[at.unwrap_or(0)]
}

/// A building or a good.
pub struct Thing {
    pub name: &'static str,
    pub text: Text,
    /// Its number in Settlers IV, 0 if that game does not have it.
    pub s4: u16,
    pub s2: Two,
}

/// What it is in Settlers II.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Two {
    No,
    Building(BuildingType),
    Good(Good),
}

impl Thing {
    pub fn is_in(&self, game: GameId) -> bool {
        match game {
            GameId::S4 => self.s4 != 0,
            GameId::S2 => self.s2 != Two::No,
            _ => false,
        }
    }
}

/// The drink that a tribe of Settlers IV brews, with the farm for it: another building for each
/// tribe.
pub const S4_DRINK: u16 = 1000;

const fn building(name: &'static str, s4: u16, s2: Option<BuildingType>, text: Text) -> Thing {
    let s2 = match s2 {
        Some(b) => Two::Building(b),
        None => Two::No,
    };
    Thing { name, text, s4, s2 }
}

const fn good(name: &'static str, s4: u16, s2: Option<Good>, text: Text) -> Thing {
    let s2 = match s2 {
        Some(g) => Two::Good(g),
        None => Two::No,
    };
    Thing { name, text, s4, s2 }
}

use BuildingType as B;

pub static BUILDINGS: [Thing; 51] = [
    building("woodcutter", 1, Some(B::Woodcutter), ["Woodcutter", "Holzfäller", "Leñador", "Bûcheron", "Лесоруб", "伐木工", "Drwal"]),
    building("forester", 2, Some(B::Forester), ["Forester", "Förster", "Guardabosques", "Forestier", "Лесник", "护林员", "Leśnik"]),
    building("sawmill", 3, Some(B::Sawmill), ["Sawmill", "Sägewerk", "Aserradero", "Scierie", "Лесопилка", "锯木厂", "Tartak"]),
    building("stonecutter", 4, Some(B::Quarry), ["Stonecutter", "Steinmetz", "Cantero", "Tailleur de pierre", "Каменотёс", "采石工", "Kamieniarz"]),
    building("well", 5, Some(B::Well), ["Well", "Wasserwerk", "Pozo", "Puits", "Колодец", "水井", "Studnia"]),
    building("fisher", 6, Some(B::Fishery), ["Fisherman", "Fischer", "Pescador", "Pêcheur", "Рыбак", "渔夫", "Rybak"]),
    building("hunter", 7, Some(B::Hunter), ["Hunter", "Jäger", "Cazador", "Chasseur", "Охотник", "猎人", "Myśliwy"]),
    building("farm", 11, Some(B::Farm), ["Grain farm", "Getreidefarm", "Granja de cereales", "Ferme céréalière", "Зерновая ферма", "谷物农场", "Gospodarstwo"]),
    building("mill", 9, Some(B::Mill), ["Mill", "Mühle", "Molino", "Moulin", "Мельница", "磨坊", "Młyn"]),
    building("bakery", 10, Some(B::Bakery), ["Bakery", "Bäckerei", "Panadería", "Boulangerie", "Пекарня", "面包房", "Piekarnia"]),
    building("ranch", 12, Some(B::PigFarm), ["Animal farm", "Tierfarm", "Granja de animales", "Ferme d'élevage", "Скотный двор", "畜牧场", "Hodowla zwierząt"]),
    building("slaughterhouse", 8, Some(B::Slaughterhouse), ["Slaughterhouse", "Schlachthaus", "Matadero", "Abattoir", "Скотобойня", "屠宰场", "Rzeźnia"]),
    building("drink", S4_DRINK, None, ["Drink for the temple", "Getränk für den Tempel", "Bebida para el templo", "Boisson pour le temple", "Напиток для храма", "神庙饮品", "Napój dla świątyni"]),
    building("brewery", 0, Some(B::Brewery), ["Brewery", "Brauerei", "Cervecería", "Brasserie", "Пивоварня", "酿酒厂", "Browar"]),
    building("coal-mine", 17, Some(B::CoalMine), ["Coal mine", "Kohlebergwerk", "Mina de carbón", "Mine de charbon", "Угольная шахта", "煤矿", "Kopalnia węgla"]),
    building("iron-mine", 15, Some(B::IronMine), ["Iron mine", "Eisenbergwerk", "Mina de hierro", "Mine de fer", "Железный рудник", "铁矿", "Kopalnia żelaza"]),
    building("gold-mine", 16, Some(B::GoldMine), ["Gold mine", "Goldbergwerk", "Mina de oro", "Mine d'or", "Золотой рудник", "金矿", "Kopalnia złota"]),
    building("stone-mine", 14, Some(B::GraniteMine), ["Stone mine", "Steinbergwerk", "Mina de piedra", "Mine de pierre", "Каменный рудник", "石矿", "Kopalnia kamienia"]),
    building("sulfur-mine", 18, None, ["Sulfur mine", "Schwefelbergwerk", "Mina de azufre", "Mine de soufre", "Серный рудник", "硫磺矿", "Kopalnia siarki"]),
    building("charcoal-maker", 25, Some(B::Charburner), ["Charcoal maker", "Köhler", "Carbonero", "Charbonnier", "Углежог", "烧炭工", "Wypalarnia węgla"]),
    building("iron-smelter", 20, Some(B::IronSmelter), ["Iron smelter", "Eisenschmelze", "Fundición de hierro", "Fonderie de fer", "Плавильня железа", "炼铁厂", "Huta żelaza"]),
    building("gold-smelter", 19, None, ["Gold smelter", "Goldschmelze", "Fundición de oro", "Fonderie d'or", "Золотоплавильня", "炼金厂", "Pracownia złotnika"]),
    building("mint", 0, Some(B::Mint), ["Mint", "Münzprägerei", "Casa de la moneda", "Hôtel des monnaies", "Монетный двор", "铸币厂", "Mennica"]),
    building("toolsmith", 21, Some(B::Metalworks), ["Toolsmith", "Werkzeugschmiede", "Herrería de herramientas", "Forge d'outils", "Кузница инструментов", "工具铺", "Kuźnia narzędzi"]),
    building("weaponsmith", 22, Some(B::Armory), ["Weaponsmith", "Waffenschmiede", "Armería", "Forge d'armes", "Оружейная кузница", "武器铺", "Pracownia płatnerza"]),
    building("barracks", 24, None, ["Barracks", "Kaserne", "Cuartel", "Caserne", "Казарма", "兵营", "Koszary"]),
    building("siege-workshop", 23, None, ["Vehicle hall", "Fahrzeughalle", "Taller de vehículos", "Atelier de véhicules", "Мастерская машин", "战车工坊", "Warsztat machin"]),
    building("ammo-maker", 28, None, ["Ammunition maker", "Munitionsmacher", "Fabricante de munición", "Fabricant de munitions", "Мастер боеприпасов", "弹药工", "Wytwórnia amunicji"]),
    building("catapult", 0, Some(B::Catapult), ["Catapult", "Katapult", "Catapulta", "Catapulte", "Катапульта", "投石机", "Katapulta"]),
    building("healer", 27, None, ["Healer", "Heiler", "Curandero", "Guérisseur", "Лекарь", "治疗师", "Uzdrowiciel"]),
    building("home-small", 40, None, ["Small residence", "Kleines Wohnhaus", "Casa pequeña", "Petite maison", "Малый дом", "小型住宅", "Mała posiadłość"]),
    building("home", 41, None, ["Medium residence", "Mittleres Wohnhaus", "Casa mediana", "Maison moyenne", "Средний дом", "中型住宅", "Średnia posiadłość"]),
    building("home-big", 42, None, ["Large residence", "Großes Wohnhaus", "Casa grande", "Grande maison", "Большой дом", "大型住宅", "Duża posiadłość"]),
    building("temple-small", 43, None, ["Small temple", "Kleiner Tempel", "Templo pequeño", "Petit temple", "Малый храм", "小神庙", "Mała świątynia"]),
    building("temple-big", 44, None, ["Large temple", "Großer Tempel", "Templo grande", "Grand temple", "Большой храм", "大神庙", "Duża świątynia"]),
    building("storehouse", 34, Some(B::Storehouse), ["Storehouse", "Lager", "Almacén", "Entrepôt", "Склад", "仓库", "Magazyn"]),
    building("market", 33, None, ["Market place", "Marktplatz", "Mercado", "Marché", "Рынок", "市场", "Targowisko"]),
    building("donkey-farm", 0, Some(B::DonkeyBreeder), ["Donkey breeder", "Eselzucht", "Criadero de burros", "Élevage d'ânes", "Ослиная ферма", "驴场", "Hodowla osłów"]),
    building("harbour", 0, Some(B::HarborBuilding), ["Harbour", "Hafen", "Puerto", "Port", "Гавань", "港口", "Port"]),
    building("shipyard", 0, Some(B::Shipyard), ["Shipyard", "Werft", "Astillero", "Chantier naval", "Верфь", "造船厂", "Stocznia"]),
    building("lookout", 45, Some(B::LookoutTower), ["Lookout tower", "Spähturm", "Atalaya", "Tour de guet", "Дозорная башня", "瞭望塔", "Wieża obserwacyjna"]),
    building("tower", 46, None, ["Small tower", "Kleiner Turm", "Torre pequeña", "Petite tour", "Малая башня", "小塔楼", "Mała wieża"]),
    building("tower-big", 47, None, ["Large tower", "Großer Turm", "Torre grande", "Grande tour", "Большая башня", "大塔楼", "Duża wieża"]),
    building("castle", 48, None, ["Castle", "Burg", "Castillo", "Château", "Замок", "城堡", "Zamek"]),
    building("hut", 0, Some(B::Barracks), ["Military hut", "Baracke", "Barraca", "Baraque", "Барак", "营房", "Barak wojskowy"]),
    building("guardhouse", 0, Some(B::Guardhouse), ["Guardhouse", "Wachstube", "Cuerpo de guardia", "Corps de garde", "Караульня", "警卫室", "Wartownia"]),
    building("watchtower", 0, Some(B::Watchtower), ["Watchtower", "Wachturm", "Torre de vigilancia", "Tour de garde", "Сторожевая башня", "望楼", "Wieża strażnicza"]),
    building("fortress", 0, Some(B::Fortress), ["Fortress", "Festung", "Fortaleza", "Forteresse", "Крепость", "要塞", "Forteca"]),
    building("statue", 64, None, ["Ornament", "Zierde", "Adorno", "Ornement", "Украшение", "装饰", "Ozdoba"]),
    building("vineyard", 0, Some(B::Vineyard), ["Vineyard", "Weinberg", "Viñedo", "Vignoble", "Виноградник", "葡萄园", "Winnica"]),
    building("winery", 0, Some(B::Winery), ["Winery", "Kelterei", "Bodega", "Cave à vin", "Винодельня", "酒庄", "Tłocznia wina"]),
];

pub static GOODS: [Thing; 28] = [
    good("log", 22, Some(Good::Wood), ["Logs", "Stämme", "Troncos", "Rondins", "Брёвна", "原木", "Kłody"]),
    good("board", 7, Some(Good::Boards), ["Boards", "Bretter", "Tablas", "Planches", "Доски", "木板", "Deski"]),
    good("stone", 32, Some(Good::Stones), ["Stones", "Steine", "Piedras", "Pierres", "Камни", "石头", "Kamień"]),
    good("fish", 11, Some(Good::Fish), ["Fish", "Fische", "Pescado", "Poisson", "Рыба", "鱼", "Ryby"]),
    good("grain", 16, Some(Good::Grain), ["Grain", "Getreide", "Cereales", "Céréales", "Зерно", "谷物", "Ziarno"]),
    good("flour", 12, Some(Good::Flour), ["Flour", "Mehl", "Harina", "Farine", "Мука", "面粉", "Mąka"]),
    good("water", 36, Some(Good::Water), ["Water", "Wasser", "Agua", "Eau", "Вода", "水", "Woda"]),
    good("bread", 9, Some(Good::Bread), ["Bread", "Brot", "Pan", "Pain", "Хлеб", "面包", "Chleb"]),
    good("meat", 24, Some(Good::Meat), ["Meat", "Fleisch", "Carne", "Viande", "Мясо", "肉", "Mięso"]),
    good("beer", 0, Some(Good::Beer), ["Beer", "Bier", "Cerveza", "Bière", "Пиво", "啤酒", "Piwo"]),
    good("coal", 10, Some(Good::Coal), ["Coal", "Kohle", "Carbón", "Charbon", "Уголь", "煤", "Węgiel"]),
    good("iron-ore", 21, Some(Good::IronOre), ["Iron ore", "Eisenerz", "Mineral de hierro", "Minerai de fer", "Железная руда", "铁矿石", "Ruda żelaza"]),
    good("gold-ore", 15, Some(Good::Gold), ["Gold ore", "Golderz", "Mineral de oro", "Minerai d'or", "Золотая руда", "金矿石", "Ruda złota"]),
    good("sulfur", 33, None, ["Sulfur", "Schwefel", "Azufre", "Soufre", "Сера", "硫磺", "Siarka"]),
    good("iron", 20, Some(Good::Iron), ["Iron", "Eisen", "Hierro", "Fer", "Железо", "铁", "Żelazo"]),
    good("gold", 14, None, ["Gold bars", "Goldbarren", "Lingotes de oro", "Lingots d'or", "Золотые слитки", "金条", "Sztabki złota"]),
    good("coins", 0, Some(Good::Coins), ["Coins", "Münzen", "Monedas", "Pièces", "Монеты", "金币", "Monety"]),
    good("sword", 34, Some(Good::Sword), ["Swords", "Schwerter", "Espadas", "Épées", "Мечи", "剑", "Miecze"]),
    good("shield", 0, Some(Good::ShieldRomans), ["Shields", "Schilde", "Escudos", "Boucliers", "Щиты", "盾牌", "Tarcze"]),
    good("bow", 8, Some(Good::Bow), ["Bows", "Bögen", "Arcos", "Arcs", "Луки", "弓", "Łuki"]),
    good("armour", 3, None, ["Armour", "Rüstungen", "Armaduras", "Armures", "Доспехи", "盔甲", "Zbroje"]),
    good("ammo", 2, None, ["Ammunition", "Munition", "Munición", "Munitions", "Боеприпасы", "弹药", "Amunicja"]),
    good("axe", 4, Some(Good::Axe), ["Axes", "Äxte", "Hachas", "Haches", "Топоры", "斧头", "Topory"]),
    good("saw", 28, Some(Good::Saw), ["Saws", "Sägen", "Sierras", "Scies", "Пилы", "锯子", "Piły"]),
    good("pickaxe", 25, Some(Good::PickAxe), ["Pickaxes", "Spitzhacken", "Picos", "Pioches", "Кирки", "镐", "Kilofy"]),
    good("shovel", 31, Some(Good::Shovel), ["Shovels", "Schaufeln", "Palas", "Pelles", "Лопаты", "铲子", "Łopaty"]),
    good("hammer", 18, Some(Good::Hammer), ["Hammers", "Hämmer", "Martillos", "Marteaux", "Молоты", "锤子", "Młotki"]),
    good("scythe", 29, Some(Good::Scythe), ["Scythes", "Sensen", "Guadañas", "Faux", "Косы", "镰刀", "Kosy"]),
];

impl PartialEq for Thing {
    fn eq(&self, other: &Thing) -> bool {
        std::ptr::eq(self, other)
    }
}

impl std::fmt::Debug for Thing {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self.name)
    }
}
