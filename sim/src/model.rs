//! Units as data: damage and armor types, passives, abilities, unit templates.

use serde::{Deserialize, Serialize};

/// Damage types.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Dmg {
    #[default]
    Pierce,
    Slash,
    Blunt,
    Fire,
    Cold,
    Shock,
    Poison,
    Acid,
}

/// Armor types: what the protection is made of.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArmorType {
    #[default]
    None,
    Soft,
    Leather,
    Chain,
    Plate,
    Cast,
    Chitin,
    HeavyChitin,
    Bone,
    Wood,
    Stone,
    Iron,
    Flame,
}

impl ArmorType {
    /// Holds the blow: damage halved.
    pub fn resists(self, d: Dmg) -> bool {
        use ArmorType::*;
        use Dmg::*;
        match self {
            Leather => d == Blunt,
            Chain => d == Slash,
            Plate => matches!(d, Slash | Pierce),
            Cast => d == Pierce,
            Chitin => d == Slash,
            HeavyChitin => matches!(d, Slash | Pierce),
            Bone => d == Pierce,
            Wood => d == Pierce,
            Stone | Iron => matches!(d, Slash | Pierce),
            _ => false,
        }
    }

    /// Breaks under the blow: damage doubled.
    pub fn weak_to(self, d: Dmg) -> bool {
        use ArmorType::*;
        use Dmg::*;
        match self {
            Soft => d == Pierce,
            Leather => d == Slash,
            Chain => d == Pierce,
            Plate | Chitin | HeavyChitin | Bone | Stone => d == Blunt,
            Wood => matches!(d, Fire | Slash),
            Flame => d == Cold,
            _ => false,
        }
    }

    pub fn immune(self, d: Dmg) -> bool {
        self == ArmorType::Flame && d == Dmg::Fire
    }

    /// Metal conducts: +50% from lightning.
    pub fn metal(self) -> bool {
        matches!(self, ArmorType::Chain | ArmorType::Plate | ArmorType::Cast | ArmorType::Iron)
    }

    /// Armor taken off by one acid hit: one, whatever the armor (twice that for cast metal was a hard counter — a
    /// crowd of barrels stripped any golem bare in two rounds).
    pub fn acid_strip(self) -> i32 {
        1
    }
}

/// Passives and weaknesses that the battle rules know about. `repr(u8)`: its kind is its first byte
/// (`Trait::kind`), which `Traits` keeps a mask of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Trait {
    /// Adjacent enemies must hit this unit first (Страж).
    Zaslon,
    /// Обложен (the Warden's weakness): every enemy close to it beyond `BESET_FREE` takes a point off its armor while it
    /// stands there — the screen that pulls them all on itself breaks when they come from every side (Страж).
    Oblozhen,
    /// Blows ignore half of the target's armor (a module: no frame has it now).
    Probivnoy,
    /// A mage: its weapon is a spell — no far-half loss, no secondary weapon; with an enemy adjacent
    /// the spell goes off one time in four (Мудрец).
    Caster,
    /// Adjacent allied golems recharge their fire and lightning modules a round sooner (Мудрец).
    Pitanie,
    /// Acid shorts the windings: silent for 2 rounds after an acid hit (Мудрец).
    Zamykanie,
    /// Each round sets one adjacent enemy on fire (Горн).
    ZharGorna,
    /// Ranged: aims at the far rows and loses nothing at long range (Орудие).
    Navodka,
    /// Adjacent allied golems mend 1 each round (Механик).
    Naladka,
    /// Does not attack (Механик).
    NoAttack,
    /// Fire deals a quarter (the Foundry class).
    FireResist75,
    /// Morale 99, never afraid (golems).
    Mindless,
    /// Poison does nothing (golems).
    PoisonImmune,
    /// Cannot be moved or knocked back (Отец колосса).
    Unstoppable,
    /// Enemies within `radius` check fear `1–die` against morale every round.
    Fear { die: u32, radius: u32 },
    /// The side's leader: its death matters (the Swarm: «Обезглавленный рой»).
    Leader,
    /// The Swarm: +1 morale for every adjacent ally, up to +4 («Стая»).
    Staya,
    /// The Swarm: a kill heals a quarter of health («Пожирание»).
    Devour,
    /// Ant: +1 to the damage bonus with 3+ adjacent allies («Строй»).
    Stroy,
    /// Wasp: flies over everyone, goes for archers and leaders first.
    Flyer,
    /// Scorpion: a blow that gets through adds `1–die` poison.
    Venom { die: u32 },
    /// Barrel: bursts with acid `1–die` on everyone adjacent when it dies, its own too.
    BurstAcid { die: u32 },
    /// Beetle: the first melee blow of the battle is ×1.5 and knocks back.
    Charge,
    /// Isopod: whoever hits it in melee takes `1–die` piercing.
    Thorns { die: u32 },
    /// Isopod: below half health curls up — +3 armor, no attacks.
    CurlUp,
    /// Grasshopper: in the first round leaps over the line into the enemy's back rows.
    Leap,
    /// Mantis: two blows a round.
    TwinBlades,
    /// Firefly: enemy archers aim at it first.
    Glow,
    /// Hive Mind: every ally has the full «Стая» bonus.
    HiveMind,
    /// Devourer: it eats every enemy that falls beside it (within a cell), whoever killed it; every 2nd meal — ×1.5
    /// health and +2 to the blow, up to twice (with its third stage every meal, thrice); it starves without meals.
    Grows,
    /// Cuckoo: a blow that gets through infects; an infected enemy that dies hatches 2 larvae
    /// (not mechanisms).
    Infects,
    /// Cuckoo: in the first round one allied worker appears in the enemy's rear («Подкидыш»).
    Changeling,
    /// Viviparous (a mutation of the Mother's pool): dying, it lets out a larva of its side — one, the larva without
    /// the trait («Живородящая»).
    Viviparous,
    /// Spitter: no shot between its spits; whoever reaches it gets only a weak bite («слабый укус»).
    Spitter,
    /// Мошкара: every third body that falls (not burnt) crumbles into a midge cloud of its side.
    Midges,
    /// The midge cloud itself: stings through any armor, enemy shooters next to it see nothing to shoot, fire burns it
    /// threefold; it thins out after a few rounds and does not count as an army.
    Cloud,
    /// Паутина: every fourth round, instead of a blow, spins a web on its cells and around them (when an enemy beside it
    /// is out of the web, or it has nothing to strike anyway); an enemy on the web is stuck — it stops walking, spends
    /// two actions tearing free and takes blows half as hard again; fire runs along the web.
    Spinner,
    /// Медовые соты: a wounded body next to its own mends a point a round; a dying one floods its cell and the cells
    /// round it with honey — enemies standing in it strike weaker; at the second level (Вязкий мёд) they wade in it,
    /// a step a round at most (`Battle::mired`); at the third the bite smears honey on the enemy.
    Honey,
    /// Почкование: wounded for the first time, it splits — a bud with half the health left steps out beside it.
    Buds,
    /// Мимикрия: the swarm takes up the weapon of the last machine it broke below half its health (or saw fall), one at a
    /// time — a Sage's or the
    /// Inventor's: the bite shocks; a Forge's: it sets alight, +1; a Guard's, a Mason's or the Architect's: the shell is
    /// two points harder; a Gun's or the Father's: the bite is blunt; a Mechanic's: it mends two a round; the Maniac's: +2.
    Mimic,
    /// Кукловод: its blows hook a machine (an infected one is hooked too); a hooked machine that falls rises for its side
    /// with a quarter of its health, its modules silent —
    /// larvae work its hull for two rounds, its own weapons turned on its own (then it falls apart, and the larvae come
    /// out).
    Puppeteer,
    /// A fallen machine worked by larvae (Кукловод): no army, it falls apart after two rounds.
    Puppet,
    /// Мираж: as the battle begins, every second body of the swarm gets a ghost twin beside it.
    Mirage,
    /// A ghost of the Hive Mind's mirage: does not strike, melts away at the first blow, no army.
    Ghost,
    /// Третья ступень (the Devourer's — on him, or on the bodies of his swarm for him): he grows on every meal, not
    /// every second, and thrice, not twice; at the third stage his every blow tramples all enemies of size 5 or less
    /// beside him.
    ThirdStage,
    /// The Devourer at the start of a run (Голод): `left` more enemies for the swarm to kill this run before it is fed;
    /// till then it starves from the 2nd round without a meal and loses a fifth of its health a round (fed: from the
    /// 3rd, a tenth).
    Hungry { left: u32 },
    /// Стрекот: every second round an enemy with four or more of these beside it loses its blow (the chirr shakes it;
    /// machines ring with it too).
    Chirr,
    /// Тесла-сеть (the Inventor): while he stands, lightning runs between his golems — each to its two nearest within
    /// `TESLA_REACH` cells — and every enemy standing on a line between two of them takes 1–`TESLA_DIE` lightning a
    /// round. He falls — the net goes dark.
    Tesla,
    /// Трофеи (the Maniac): an enemy that falls within 3 cells of him — he tears a part off it and bolts it on the golem
    /// nearest to it, for the rest of the battle (at most two a golem): a wasp's wings make it fly, a scorpion's sting
    /// poisons, a beetle's horn charges, a woodlouse's shell pricks, a mantis's scythes strike twice, a grasshopper's legs
    /// leap, a barrel's sack bursts with acid, a firefly's lantern flashes, an ant's jaws +1; a machine gives its first
    /// module, a leader its head on a pike (terror).
    Trophies,
    /// A wall segment of the Architect's (Стена): stands, does not strike, holds a whole cell; no army. The enemy goes
    /// round it, and breaks it only when there is nothing else beside to strike; shooters do not waste shots on it.
    /// Укрытие: a shot at one of its own beside it does half (`Battle::behind_wall`).
    Wall,
    /// A building of the defense (docs/DEFENSE.md): stands where it was built, never moves, flees or falls apart in
    /// fear; no army — but the enemy goes for it like for any body of the player's, and breaks it.
    Building,
    /// Осада (the defense's waves): goes for the nearest building or wall rather than the nearest body, and strikes
    /// buildings and walls twice as hard.
    Siege,
    /// Налёт (the defense's waves): a flyer that goes over the walls for the rear — the nearest building that neither
    /// shoots nor holds.
    Raider,
    /// Сержант (the Order's Выслуга): he does not run, nor those of his within 2 cells; they strike whom he strikes.
    Sergeant,
    /// Вожак (the Thicket's Матёрость): he does not run, nor the beasts of his within 3 cells, fire or no; they strike
    /// whom he strikes.
    Alpha,
    /// Костница (the bone colossus): every round it takes in a corpse within 2 cells — +10 health, up to twice its own;
    /// a corpse taken in does not rise.
    Ossuary,
    /// Метаморфоз (the Mother): a larva of her side that has lived three rounds pupates and comes out as the form that
    /// has killed the most in this battle — the brood turns into whatever wins.
    Metamorph,
    /// Эпидемия (the Plague): every fourth round she spits spores at the nearest enemy, however far — it is infected;
    /// and while she stands, the infection runs on its own — every round an infected enemy passes it to one of its own
    /// beside it, one time in three. Мёртвое гниёт: while she stands, her sickness takes the undead too — they rot, but
    /// pass it to no one (`Battle::plague_up`).
    Contagion,
    /// Память роя (the Hive Mind, its run's rule): the swarm remembers the kind of enemy (index `k` into `KNOWN`) that
    /// killed the most of it in a battle, and goes for it first for the rest of the run.
    Knows { k: u8 },
    /// Громоотвод (a module of the Foundry's): lightning from the sky goes for it three times as readily and runs off
    /// into the ground, as does a jolt through slime — neither does it any harm.
    Grounded,
    /// Сухой хитин (a doctrine of the swarm's): its fallen leave a dry crust, not slime — lightning does not run
    /// through it, and nothing nests in it.
    DryChitin,
    /// A set of finds of one element (three or more in the army): what it does for the whole side (`Element`).
    Set { e: Element },
    /// Раскалённая броня (a module): the first to strike it in melee in a round catches fire.
    HotArmor,
    /// Огненные (an elite's): its blows set alight; fire does it a quarter.
    Blazing,
    /// В масле (an elite's): the battle begins with oil under it.
    Oily,
    /// В слизи (an elite's): the battle begins with slime under it.
    Slimy,
    /// Живучие (an elite's): the first blow that would kill it leaves it on 1.
    Stubborn,
    /// A boss: at half its health it goes into its second phase (each leader its own).
    Boss,
    // ---- not numbers but habits (CONCEPT.md, «Повадки вместо цифр»)
    /// Ростовой щит: the allies right behind it (beside it, farther from the shooter) can't be shot at.
    TowerShield,
    /// Длинный ствол: a shot goes through — the enemy right behind the target takes half.
    Pierce,
    /// Искрящий молот: every blow throws a spark — an enemy beside the target catches fire.
    Sparks,
    /// Живой факел: burns the whole battle and takes no harm of it; its blows set alight, it lights the night.
    Torch,
    /// Длинные лапы: the sting reaches the one right behind the target too.
    Reach,
    /// Дальний плевок: the acid splashes the target's neighbours, half each.
    Splash,
    /// Бугристые надкрылья: a blow its shell stops whole glances off into another enemy beside it.
    Ricochet,
    /// Известковый панцирь: curled up, it draws the blows of the enemies beside it (a living shield).
    Bulwark,
    /// Знамя (the leader brings it): when half the army has fallen, the banner rises — whoever stands picks it up — the
    /// rest are mended a quarter and stand fast, once a battle.
    Banner,
    /// Кровавая чаша: its kill mends its own beside it, 2 each.
    Chalice,
    /// Тяжёлая наковальня, Рвущие челюсти: every blow that gets through takes a point of armor off.
    Crush,
    /// Колокол тревоги (on the leader): every fourth round it rings — the enemies within 2 cells of it are stunned.
    Bell,
    /// Гранёные кости: the highest roll of the die strikes double and stuns.
    LoadedDice,
    /// Песочные часы: the first blow that would kill it turns its time back — to the health it had as the round began.
    Hourglass,
    /// Фонарь дальнобоя: its shots set alight, and it sees in the night.
    Flare,
    /// Сброс плит (the Colossus): with every quarter of his health lost a plate falls off onto the enemies beside him.
    ShedPlates,
    /// Цепной шокер (the Inventor): his blow leaps to two enemies beside the target, half each.
    Chain,
    /// Пила-вихрь (the Maniac): his blow cuts every enemy beside him.
    Whirl,
    /// Каменный дождь (the Architect): his walls, falling, crush the enemies beside them.
    Rubble,
    /// Кирпичи навесом (the Architect): his throw lands on the whole cell, the small ones there stunned one time in two.
    Lob,
    /// Живой щит (the Mother): a blow at her is taken by a body of hers beside her.
    Escort,
    /// Воля роя (the Hive Mind): his swarm does not flee.
    Rally,
    /// Пси-отпор (the Hive Mind): whoever strikes him close loses its thought — skips its next blow.
    MindWard,
    /// Отрыжка (the Devourer): a meal digested, he spits its acid over the enemies within 2 cells.
    Belch,
    /// Кислотная кровь (the Devourer): whoever strikes him close is splashed with acid.
    AcidBlood,
    /// Чумная кровь (the Plague): whoever kills a body of hers close is infected.
    PlagueBlood,
    /// Кокон (the Plague): the first blow that would kill her, she pupates: half her health back, two rounds still.
    Cocoon,
    /// Ударная волна (the Colossus): his quake throws back all it strikes (and they bowl over the others).
    Shockwave,
    /// Засада (the Mother): her larvae hatch out of the ground beside the nearest enemy.
    Ambush,
    /// Mends 2 a round (the Devourer who ate Mechanics).
    Regen,
    // ---- the swarm's mutations by its leader (CONCEPT.md, «Рой — масса и мутации»); a habit's level is its copies
    // on the body (`Template::level`): each level a new trick, not a bigger number (what each does is in battle/)
    /// Скороспелки (the Mother's): her larvae pupate a round sooner (two at the second level).
    Ripen,
    /// Наследие (the Mother's): the side's larvae are born with the swarm's habits; at the second level its whole body,
    /// at the third — adult at once.
    Heirs,
    /// Подкидыши (the Mother's): as the battle begins, two larvae a level hatch behind the enemy's lines.
    Foundlings,
    /// Предсмертный крик (the Hive Mind's): who kills it takes a level of harm into its mind, through any armor.
    DeathCry,
    /// Помутнение (the Hive Mind's): a blow of it that gets through muddles the target one time in three (in two, every
    /// time): next round it strikes one of its own beside it, or no one.
    Muddle,
    /// Пси-щит (the Hive Mind's): who strikes it close loses its next blow, one time in three (in two, every time).
    PsiWard,
    /// Подношение (the Devourer's): enemies the swarm kills a level of cells farther from him are his meals too.
    Tribute,
    /// Жертвенность (the Devourer's): the Devourer wounded below half (three quarters at the second level) eats one of
    /// his own beside him every round; at the third it is a meal he grows on.
    Sacrifice,
    /// Желудок роя (the Devourer's): a body of his that falls mends him a level of health.
    Stomach,
    /// Свора (the Devourer's): the enemy he strikes is the one his whole swarm goes for.
    Pack,
    /// Гниль (the Plague's): every enemy her swarm has infected loses a level of health a round, through any armor.
    Rot,
    /// Ржа (the Plague's): every machine her swarm has infected loses a point of armor every third round (second, every).
    Rust,
    /// Споры (the Plague's): falling, it bursts with spores — enemies within a level of cells are infected.
    Spores,
    /// Носители (the Plague's): the infection runs among the enemy without the Plague too, and faster at higher levels.
    Carriers,
    /// Восставшие (the Plague's): every third body that falls (second, every) rises once with half its health.
    Undying,
    /// A body of the Plague's that has risen once: it does not rise again.
    Husk,
    /// Пиявки (the Devourer's): a bite of it that gets through mends the Devourer a level of health.
    Leech,
    /// Телохранители (the Devourer's): a blow at the Devourer is taken by a body of his beside him; at the second level
    /// he mends 2 a round.
    Bodyguard,
    /// Пси-стрела (the Hive Mind's): the mark of its bolt (`Ability::Bolt`); at the second level the thought leaps on to
    /// one beside the target, at the third it stuns.
    PsiBolt,
    // ---- the world's enemies (CONCEPT.md, «Враги»): the Order, the Graveyard, the Thicket
    /// Перезарядка (the Order's crossbowman): it shoots every second round, reloading between.
    Reload,
    /// Молитва (the Order's chaplain): every third round its own within two cells mend 2; while it stands, they do not
    /// run.
    Prayer,
    /// Нежить (the Graveyard's): no fear, no poison, no sickness, no muddled mind; fire burns it twice as hard.
    Undead,
    /// Собирается снова (the skeleton): fallen, it gets up once with all its health — unless fire or a blunt blow
    /// broke it, or it was eaten.
    Reassemble,
    /// Паралич (the ghoul): a bite that gets through stuns a small one (size 2 or less), one time in two.
    Paralyze,
    /// Охота стаей (the wolf): +1 to its bite for every other wolf beside the target, up to +3.
    Hunt,
    /// Зверь (the Thicket's): it fears fire — set alight, it checks its nerve, hard.
    Wild,
    /// Поднятый (by the Necromancer): no army; it falls apart when he falls.
    Raised,
    /// Стена щитов (the shieldman): +1 armor for every allied shieldman beside it, up to +2.
    ShieldWall,
    /// Против великанов (the pikeman): its blows at a giant, an enemy of size 5 or more (more than one cell), +2.
    GiantBane,
    /// Павеза (the crossbowman): while it winds its crossbow it stands behind its shield — shots at it do half.
    Pavise,
    /// Мученик (the chaplain): when it falls, its own within 2 cells mend 3 and strike +1 for the rest of the battle.
    Martyr,
    /// Рыцарский вызов (the Master): his blows at a leader or a boss +2.
    Duel,
    /// Пустые рёбра (the skeleton): a shot goes through its ribs — blades, points and stones shot at it do half.
    Hollow,
    /// Жажда крови (the ghoul): +2 to its bite at an enemy below half its health.
    Bloodlust,
    /// Бесплотная (the mourner): blades, points and blunt blows do half; fire, lightning, cold and acid whole.
    Incorporeal,
    /// Вытягивание жизни (the barrow-wight): its blow that gets through mends it a quarter of the harm (a half was too
    /// much against the swarm: a hundred bites could never outpace it).
    Drain,
    /// Костяной щит (the Necromancer): a blow at him is taken by a dead one of his side beside him.
    BoneShield,
    /// Подрезать жилы (the wolf): a bite that gets through holds the bitten in place next round.
    Hamstring,
    /// Ярость (the boar, the bear): below half its health, +2 to its blow.
    Rage,
    /// Выклевать глаза (the crows): a peck that gets through blinds the target for a round, one time in three.
    Peck,
    /// Корни (the Master of the Thicket): every third round roots hold every enemy within 2 cells in place for a round.
    Roots,
    // ---- the Foundry's weapons (finds.ron; the limb mounts that fire besides the blow are abilities)
    /// Многоствольник (on a Gun): the barrels spin up — its first round of fire one shot, the second two, from the third
    /// on three; every round it does not fire, a barrel less. Armor takes its share off every shot: a hail against the
    /// bare, a patter on plate.
    Gatling,
    /// Цепная пила: it bites in from the first blow — +3, and every blow in a row at the one same enemy +3 on the one
    /// before, up to +9 (`battle::SAW_BITE`, `SAW_DEEP`); a new target, and it starts again.
    Saw,
    /// Коса-маятник: its blow sweeps on through the `SWEEP_ARC` enemies beside it nearest the target, each next one 1
    /// weaker (the arc of CONCEPT.md, «Оружие»); the heavy arm swings last in the round (its initiative is the find's).
    Sweep,
    // ---- the Foundry's modules that change how the battle moves (CONCEPT.md, «Корпус, детали и модули»)
    /// Якорь (a Guard's): nothing moves it (no knockback, no pull, no throw); it walks up to the front, and once an
    /// enemy is beside it, it roots and walks no more; an enemy on foot that steps beside it is held there for the
    /// round: it holds a front. (Rooted from the start it was −10 % on the module stand: it never reached the front.)
    Anchor,
    /// Отбойник (a Gun's): its blow knocks the struck one a cell back; with a wall, the field's edge or another body
    /// right behind it there is no room — the blow is double instead.
    Breaker,
    /// Отражатель (the Inventor's augment): the first blow of an enemy in the battle comes back at the one who struck,
    /// of the same kind; it takes nothing.
    Reflector,
    /// Пружинный рывок (the Inventor's augment): as the battle begins it springs to the nearest enemy within 6 cells.
    Spring,
    /// Ноги-пилы (the Maniac's): it rolls on saws — every step it takes cuts the enemies beside where it comes, 1–4
    /// slashing, one cut a round each; and it rolls a cell farther a round.
    SawLegs,
    /// Гусеницы: it rolls straight through enemies two sizes smaller than itself and crushes them (1–6 +2 crushing,
    /// the survivors thrown aside); a bigger one stops it.
    Tracks,
    /// Гаснет (the Forge's weakness): cold puts its firebox out — for 2 rounds its heat and fire modules are silent.
    Gasnet,
    /// A construction module of the Architect's (Чертёжная мастерская): the golem deploys — as an enemy comes within
    /// 3 cells, or all at once on the 2nd round when the Architect leads (Сигнал к развёртыванию) — and is a building
    /// from then on: it walks no more, nothing moves it, and it does what its build does (`Build`). Долгая стройка:
    /// till it has deployed, it does not strike.
    Build { b: Build },
    /// Сигнал к развёртыванию (the Architect): his golems with construction modules deploy all at once on the 2nd round.
    Signal,
    /// Камень к камню (the Architect): his deployed golems beside one another or beside his walls mend 1 a round.
    Keystone,
    // ---- the frame pools' modules (CONCEPT.md, «Пулы модулей по фреймам»)
    /// Дымовая труба (a Forge's): the cells beside it are in smoke — an enemy's shot into them or out of them misses
    /// one time in two (its own side's shooters see through their own smoke).
    Smokestack,
    /// Жадная топка (a Forge's): its firebox swallows the fire round it — an enemy that falls burning within 2 cells
    /// feeds it, and fed three times it spits a fireball (its own, besides its blow). The firebox doused, it is cold.
    Greedy,
    /// Калёное ядро (a Gun's): the ball rolls on past the one it hit, straight on for 2 cells, and leaves a burning
    /// trail — the enemies in it struck half and set alight.
    Hotshot,
    /// Запасные части (a Mechanic's): a golem broken beside him (the defense) is hauled back and out again twice as
    /// soon — the parts are at hand.
    Spares,
    // ---- the rare modules (CONCEPT.md, «Редкие модули») and the cores (a golem's one core, `run::Member::core`)
    /// Сопла: once a battle, a dash on a jet of fire straight at an enemy 3 cells off or more, up to 4 cells (to beside
    /// it at most); the cells left behind burn, its blows that round set alight, and it stands the next round.
    Nozzles,
    /// Скачущее ядро (a Gun's): from the one it hit the ball bounces on to the nearest enemy within 2 cells not hit yet,
    /// 3 times; it sets the first alight, and each it bounces to takes half and catches fire.
    Bounce,
    /// Огненный смерч: once a battle, with 2 fires or more within 3 cells of it — burning cells, burning bodies — they
    /// merge into a firestorm that roams at the enemy 3 rounds, 2 cells a round: 1–6 +2 fire to every enemy beside it,
    /// set alight.
    Firestorm,
    /// Колёса-жернова (rare legs): it rolls straight on, over the enemies smaller by 2 sizes (1–6 +2 blunt, thrown
    /// aside), and cannot stop till something stops it — the edge, a wall, its own, a big enemy; then it turns at its
    /// goal.
    Mill,
    /// Щит-купол: an enemy's shot (not a spell) at it or at one of its own beside it breaks on the dome — unless shot
    /// from under the dome.
    Dome,
    /// Кочерга (a rare arm): its blow throws the enemy into the nearest burning cell within 2 of it, and it flares up;
    /// nothing burning near, it rakes the coals — the enemy's own cell catches.
    Poker,
    /// Огненное ядро: its own blows set alight. Any core but the cast one: a quarter less health.
    FireCore,
    /// Грозовое ядро: its blows leap to two enemies beside the struck one, half, as lightning; one in metal (or a
    /// machine) struck stunned one time in three.
    VoltCore,
    /// Котёл-бомба (a core): broken, it blows up — 1–8 +2 fire to every enemy beside it, set alight and thrown a cell
    /// back.
    BombCore,
    // ---- the swarm's grafts (finds.ron, `on`): each grows on one mutation and gives it a new trick
    /// Ядовитый шёлк (on the web): an enemy caught in the swarm's web takes 1–3 poison every round it stays there.
    VenomSilk,
    /// Месть выводка (on the viviparous): the larva a fallen body lets out hatches beside the one who killed it.
    Avenge,
    /// Немота (on the psi bolt): the bolt goes at the enemy within its reach that strikes hardest, and the one it
    /// strikes is silenced — it loses its next action (no blow, no step, no spell).
    Hush,
    /// Лопающийся мираж (on the mirage): a ghost melting away under a blow from beside it bursts in the striker's face —
    /// that one is stunned (one stun a ghost: a crowd of ghosts on the late swarm stunned the whole enemy line).
    Pop,
    /// Ненасытность (on the leeches): what the leeches bring a Devourer at full health is not lost — every 8 of it
    /// is a meal for him (he grows on meals).
    Gluttony,
    /// Споровый ветер (on the spores): the spores of a falling body reach the enemies within 2 cells, not only beside it.
    SporeWind,
    /// Чумной костяк (on the risen): a body risen again infects whom its bite gets through to.
    PlagueMarrow,
    // ---- the artifacts' habits (CONCEPT.md, «Артефакты»; what the first eight give is above)
    /// Шальная искра: its blow's die is the spark's (the template's numbers); this marks the die's highest faces.
    Spark,
    /// Вербовочный барабан (on the leader): an enemy that runs, anywhere on the field, comes over to its side.
    Drum,
    /// Цепь каторжника: whoever kills it is chained where it stands for 2 rounds.
    Shackle,
    /// Зеркало одиночества: with none of its own beside it, it strikes double.
    Lone,
    /// Подзорная труба: a shooter that aims at the enemy's shooters and casters first.
    Spyglass,
    /// Смоляной горшок (on the leader): as the battle begins tar is poured under the enemy's front — it is held fast
    /// its first round, and the tar burns like oil.
    Tar,
    /// Кадило (on the leader): its smoke — the enemy's shots and spells at its army half as hard the first 3 rounds.
    Censer,
    /// Медвежий капкан (on the leader): the first enemy to come beside one of its army is caught — held 3 rounds,
    /// stunned once.
    Trap,
    /// An artifact awoken: what it changes is in battle/ (and `run::Artifact::apply`).
    Awake { a: Artifact },
    /// Two artifacts of a hidden pair together: their third effect (battle/).
    Bond { p: Pair },
    // ---- the leaders' paths (growth.ron: two paths of three steps each; the third — the path's summit)
    /// Ярость машины (the Colossus): below half his health his quake comes every 2 rounds and a cell wider.
    Fury,
    /// Второе сердце (the Colossus): once a battle the blow that would break him leaves him half his health, and his
    /// quake goes off the next round whatever its time.
    SecondHeart,
    /// Сеть на всю базу (the Inventor): the Foundry's buildings are nodes of his tesla net too.
    Grid,
    /// Прототип (the Inventor): his augment raises the modules of every golem of his on the field, not only beside him.
    Prototype,
    /// Мясорубка (the Maniac): a kill of his and the next round he acts first and strikes twice.
    Frenzy,
    /// Это должно работать! (the Maniac): a building of his base that falls bursts into parts on the enemies round it.
    Junk,
    /// Бойницы (the Architect): his walls (the blueprint's, the masons') shoot at the nearest enemy within 4 cells.
    Loopholes,
    /// Артель мастеров (the Architect): as a wave is broken, his masons build the ruins of his base again, a ruin a
    /// mason standing, for nothing.
    Guild,
    /// Кладка в падали (the Mother): an enemy falling within 2 cells of her lets out a larva of hers.
    CarrionBrood,
    /// Матка не умирает (the Mother): once a wave, fallen, she comes out again at once from a chamber of the hive with
    /// half her health.
    Reborn,
    /// Бездна (the Devourer): he swallows anyone but a boss, however big.
    Abyss,
    /// Выводок из брюха (the Devourer): a meal digested, he spits out two larvae of his swarm.
    BellyBrood,
    /// Мор (the Plague): an enemy her swarm has infected bursts as it falls — the enemies beside it are infected.
    Pestilence,
    /// Перерождение (the Plague): pupating, she lets out three larvae round her cocoon.
    Rebirth,
    /// Захваченный (the Hive Mind's capture, the recruiting drum's turncoat): an enemy's body fighting for the side
    /// that took it till the battle is over (the defense: its wave broken); it does not count toward the swarm's limit.
    Thrall,
    /// Матёрый (a defense wave's body a rank up, once for each rank): its blow, having felled the one struck, goes on with
    /// what is left into the enemies beside it — one at the first rank, three at the second, seven from the third
    /// (`Battle::carry_on`); and its mind holds — the muddle and the chirr take it one time in its rank and one
    /// (`Battle::steady`).
    Seasoned,
    // ---- the leaders' own bodies (docs/DEFENSE.md, «Свои бойцы лидеров»)
    /// Свита (the Father's plate-bearer, the Mother's praetorian): it keeps within `RETINUE` cells of its side's leader —
    /// strayed further, it goes back to him before the enemy.
    Retinue,
    /// Наследник (the Father's): while its side's leader is off the field (fallen), its blows are twice as hard and it
    /// is not to be stopped.
    Heir,
    /// Подопытный (the Inventor's): cast with two of his augments drawn at random, one more for each wave broken while it
    /// stands, `SUBJECT_MOST` at most (the defense, `Defense::experiment`).
    Subject,
    /// Динамо (the Inventor's): while it stands, the net runs though the Inventor has fallen — it is the net's source.
    Dynamo,
    /// Сборный (the Maniac's): it takes `HOARD` trophies, not two; cast while a scrap heap stands, it is bolted together
    /// out of its pile (the defense: `HOARD` parts of it at most — +1 to its blow and `HOARD_HP` health each).
    Hoard,
    /// Смертник (the Maniac's): with two enemies beside it, or one and itself below half its health, it blows up — 2–12
    /// fire to everyone within a cell, its own too (Без техники безопасности), set alight; it is gone.
    Bomber,
    /// Требушет (the Architect's): beside a wall of its side its volley +2; it does not throw it within two cells.
    Trebuchet,
    /// Преторианка (the Mother's): beside its side's leader it takes the blow meant for her (once a round).
    Praetorian,
    /// Ретранслятор (the Hive Mind's): while it stands, the Mind's bond holds — every ally has the full «Стая» — though
    /// the Mind has fallen.
    Relay,
    /// Мясной мешок (the Devourer's): fallen within `LARDER_EAT` cells of its side's Devourer, it is his meal — two
    /// meals, healed by all its health.
    Larder,
    /// Носитель (the Plague's): falling, it bursts — every enemy within two cells is infected and takes 1–4 acid.
    Carrier,
    /// Кукушонок (the Plague's): the defense hatches it in the enemy's rear, behind the wave.
    Rear,
    /// Каста (kept apart): a swarm leader's own — over the swarm's limit, the hive keeps it apart and lays it again
    /// as it falls.
    Kept,
}

/// What a construction module makes of a deployed golem (CONCEPT.md, «Зодчий»).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Build {
    /// Бойницы (a Gun): a tower — it shoots two cells farther, and shots at it do half.
    Loopholes,
    /// Щит-стена (a Guard): a wall segment rises on either side of it, in line with its front.
    ShieldWall,
    /// Створки (a Guard): a gate — its own walk through it, the enemy does not.
    Gates,
    /// Смоляной котёл (a Forge): every 3rd round it pours boiling tar on the cells before it — the enemies there are
    /// held fast a round, and the tar burns like oil.
    Cauldron,
    /// Пресс (a Guard): it digs in — the first enemy that comes beside it is crushed, 4–24 crushing.
    Press,
    /// Громовая вышка (a Sage): every 2nd round lightning at the nearest enemy within 4 cells, 1–8 +2.
    Tower,
    /// Подъёмная стрела (a Mechanic): every 3rd round it lifts a golem of its own beside it, below half its health
    /// with an enemy at it, out of the fight to the free place nearby farthest from the enemy.
    Crane,
    /// Полевая кузня (a Mechanic): every 2nd round it mends the most worn golem within 2 cells, 6.
    Forge,
}

impl Build {
    pub const ALL: [Build; 8] = [Build::Loopholes, Build::ShieldWall, Build::Gates, Build::Cauldron, Build::Press, Build::Tower, Build::Crane, Build::Forge];

    /// The find that carries it (finds.ron), and its words.
    pub fn key(self) -> &'static str {
        match self {
            Build::Loopholes => "w_tower",
            Build::ShieldWall => "w_wall",
            Build::Gates => "w_gate",
            Build::Cauldron => "w_pitch",
            Build::Press => "w_press",
            Build::Tower => "w_thunder",
            Build::Crane => "w_boom",
            Build::Forge => "w_forge",
        }
    }
}

/// What a find is made of, its element: three finds of one element in an army make a set (`Trait::Set`) — the
/// Foundry's fire, lightning, iron and impact, the swarm's nest, venom, wing and shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Element {
    Fire,
    Volt,
    Iron,
    Impact,
    Nest,
    Venom,
    Wing,
    Shell,
}

impl Element {
    pub const ALL: [Element; 8] = [Element::Fire, Element::Volt, Element::Iron, Element::Impact, Element::Nest, Element::Venom, Element::Wing, Element::Shell];

    pub fn key(self) -> &'static str {
        match self {
            Element::Fire => "fire",
            Element::Volt => "volt",
            Element::Iron => "iron",
            Element::Impact => "impact",
            Element::Nest => "nest",
            Element::Venom => "venom",
            Element::Wing => "wing",
            Element::Shell => "shell",
        }
    }

    pub fn bit(self) -> u16 {
        1 << (self as u16)
    }
}

/// An artifact: always passive, it changes the player's army as the battle begins (`run::Run::body`). Each has its
/// icon in the kit's artifact atlas (its place in `ALL`), a hidden pair (`Pair`) and an awakening: a count of what it
/// did in battles (`Battle::marks`) that, reached, makes it stronger (`Trait::Awake`) — CONCEPT.md, «Артефакты».
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Artifact {
    /// Знамя (the leader): half the army fallen, the banner rises — the rest mended a quarter, their fear gone. Wakes
    /// with the army's fallen: from then on no one of the army runs.
    Znamya,
    /// Сапоги скорохода: every first blow from the run-up. Wakes with the charges: a kill gives a new run-up.
    Sapogi,
    /// Кровавая чаша: a kill mends those beside the killer. Wakes with what it mended: one of its own falling mends
    /// those beside it too.
    Chasha,
    /// Тяжёлая наковальня: every blow that gets through flattens a point of armor, but they strike last. Wakes with the
    /// armor flattened: they strike in their turn again.
    Nakovalnya,
    /// Колокол тревоги (the leader): every fourth round the enemies within 2 cells are stunned. Wakes with the stunned:
    /// it rings every third round.
    Kolokol,
    /// Гранёные кости: the die's highest face strikes double and stuns. Wakes with those blows: the face below it too.
    Grani,
    /// Песочные часы: the first blow that would kill turns time back. Wakes with the rewinds: the one who struck it
    /// is stunned.
    Chasy,
    /// Туманный фонарь (shooters): the shots set alight, they see in the night. Wakes with the enemies set alight:
    /// they reach a cell further.
    Fonar,
    /// Шальная искра: the blow's die twice as big, its bonus less by half the old die — a miss or a blow right through.
    /// Wakes with the die's highest faces: those set the struck one alight.
    Iskra,
    /// Вербовочный барабан (the leader): an enemy that runs, anywhere on the field, comes over to the army with the
    /// health it had. Wakes with the turned: they come over mended whole.
    Baraban,
    /// Цепь каторжника: whoever kills one of the army is chained where it stands for 2 rounds. Wakes with the chained:
    /// blows at a chained one are half as hard again.
    Tsep,
    /// Зеркало одиночества: one with none of its own beside it strikes double. Wakes with those blows: a blow at a lone
    /// one strikes its striker back with half of it.
    Zerkalo,
    /// Подзорная труба (shooters): the enemy's shooters and casters first. Wakes with the shots at them: the far half
    /// of the range no longer halves a shot.
    Truba,
    /// Смоляной горшок (the leader): as the battle begins tar under the enemy's front — held fast its first round, and
    /// it burns. Wakes with the held: under the enemy's whole army.
    Smola,
    /// Кадило (the leader): the smoke — the enemy's shots and spells at the army are half as hard the first 3 rounds.
    /// Wakes with the shots it softened: the smoke holds the whole battle.
    Kadilo,
    /// Медвежий капкан (the leader): the first enemy to come beside one of the army is caught — held 3 rounds, stunned
    /// once. Wakes with the caught: the trap is set again every third round.
    Kapkan,
}

impl Artifact {
    pub const ALL: [Artifact; 16] = [
        Artifact::Znamya,
        Artifact::Sapogi,
        Artifact::Chasha,
        Artifact::Nakovalnya,
        Artifact::Kolokol,
        Artifact::Grani,
        Artifact::Chasy,
        Artifact::Fonar,
        Artifact::Iskra,
        Artifact::Baraban,
        Artifact::Tsep,
        Artifact::Zerkalo,
        Artifact::Truba,
        Artifact::Smola,
        Artifact::Kadilo,
        Artifact::Kapkan,
    ];

    /// The icon's name in the artifact atlas, and the key of its words in the game.
    pub fn key(self) -> &'static str {
        match self {
            Artifact::Znamya => "banner",
            Artifact::Sapogi => "boots",
            Artifact::Chasha => "chalice",
            Artifact::Nakovalnya => "anvil",
            Artifact::Kolokol => "bell",
            Artifact::Grani => "dice",
            Artifact::Chasy => "hourglass",
            Artifact::Fonar => "fog_lantern",
            Artifact::Iskra => "spark",
            Artifact::Baraban => "drum",
            Artifact::Tsep => "chain",
            Artifact::Zerkalo => "mirror",
            Artifact::Truba => "spyglass",
            Artifact::Smola => "tar",
            Artifact::Kadilo => "censer",
            Artifact::Kapkan => "trap",
        }
    }

    /// Its place in `ALL` (the atlas, the counts of its awakening).
    pub fn idx(self) -> usize {
        self as usize
    }

    /// Whether it is any use to an army with shooters only (the lantern, the spyglass): the swarm has none, and is
    /// never offered them.
    pub fn shooters_only(self) -> bool {
        matches!(self, Artifact::Fonar | Artifact::Truba)
    }

    /// The other half of its hidden pair.
    pub fn partner(self) -> Artifact {
        let (a, b) = Pair::of(self).parts();
        if a == self {
            b
        } else {
            a
        }
    }
}

/// A hidden pair: two artifacts together switch on a third effect (CONCEPT.md, «Артефакты»). Each artifact has one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Pair {
    /// Кузнечный набат (the anvil and the bell): every ring flattens a point of armor off each one it stuns.
    Nabat,
    /// Шулер (the dice and the spark): every blow rolls twice, the better one counts.
    Shuler,
    /// Причастие (the chalice and the censer): the chalice mends its own within 2 cells, not only beside.
    Prichastie,
    /// Огненный вал (the lantern and the tar): the tar is alight as the battle begins.
    Val,
    /// Под знамёна (the banner and the drum): the leader is terrible — the enemies within 2 cells of it lose heart.
    Znamena,
    /// Загонная охота (the boots and the trap): a blow from the run-up holds the struck one where it stands a round.
    Okhota,
    /// Срок (the hourglass and the chain): a chained one serves its term stunned.
    Srok,
    /// Блик (the mirror and the spyglass): as the battle begins the enemy's shooters and casters are blinded 2 rounds.
    Blik,
}

impl Pair {
    pub const ALL: [Pair; 8] = [Pair::Nabat, Pair::Shuler, Pair::Prichastie, Pair::Val, Pair::Znamena, Pair::Okhota, Pair::Srok, Pair::Blik];

    /// The two artifacts it is made of.
    pub fn parts(self) -> (Artifact, Artifact) {
        match self {
            Pair::Nabat => (Artifact::Nakovalnya, Artifact::Kolokol),
            Pair::Shuler => (Artifact::Grani, Artifact::Iskra),
            Pair::Prichastie => (Artifact::Chasha, Artifact::Kadilo),
            Pair::Val => (Artifact::Fonar, Artifact::Smola),
            Pair::Znamena => (Artifact::Znamya, Artifact::Baraban),
            Pair::Okhota => (Artifact::Sapogi, Artifact::Kapkan),
            Pair::Srok => (Artifact::Chasy, Artifact::Tsep),
            Pair::Blik => (Artifact::Zerkalo, Artifact::Truba),
        }
    }

    /// The pair an artifact is a half of.
    pub fn of(a: Artifact) -> Pair {
        Pair::ALL.into_iter().find(|p| p.parts().0 == a || p.parts().1 == a).expect("every artifact has its pair")
    }

    /// The key of its words in the game.
    pub fn key(self) -> &'static str {
        match self {
            Pair::Nabat => "forge_alarm",
            Pair::Shuler => "cardsharp",
            Pair::Prichastie => "communion",
            Pair::Val => "fire_wall",
            Pair::Znamena => "colours",
            Pair::Okhota => "drive",
            Pair::Srok => "term",
            Pair::Blik => "glint",
        }
    }
}

/// What an elite enemy is besides its numbers (a road with an elite brings one): armored, blazing, standing in oil or
/// in slime, hard to kill, unstoppable.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Affix {
    #[default]
    None,
    Armored,
    Blazing,
    Oily,
    Slimy,
    Stubborn,
    Unstoppable,
}

impl Affix {
    pub const ALL: [Affix; 6] = [Affix::Armored, Affix::Blazing, Affix::Oily, Affix::Slimy, Affix::Stubborn, Affix::Unstoppable];

    pub fn key(self) -> &'static str {
        match self {
            Affix::None => "none",
            Affix::Armored => "armored",
            Affix::Blazing => "blazing",
            Affix::Oily => "oily",
            Affix::Slimy => "slimy",
            Affix::Stubborn => "stubborn",
            Affix::Unstoppable => "unstoppable",
        }
    }

    /// Puts it on a body of the enemy.
    pub fn apply(self, t: &mut Template) {
        let mut add = |x: Trait| {
            if !t.traits.contains(&x) {
                t.traits.push(x);
            }
        };
        match self {
            Affix::None => {}
            Affix::Armored => t.armor += 2,
            Affix::Blazing => {
                add(Trait::Blazing);
                add(Trait::FireResist75);
            }
            Affix::Oily => add(Trait::Oily),
            Affix::Slimy => add(Trait::Slimy),
            Affix::Stubborn => add(Trait::Stubborn),
            Affix::Unstoppable => add(Trait::Unstoppable),
        }
    }
}

/// The enemies the Hive Mind can remember (Память роя) and the Devourer can live on (Ты — то, что ты ешь), by units.ron
/// key: `Trait::Knows { k }` is an index here. The world's enemies (CONCEPT.md, «Враги») — the swarm meets no golems.
pub const KNOWN: [&str; 15] = [
    "shchitonosets",
    "pikiner",
    "arbaletchik",
    "kapellan",
    "skelet",
    "upyr",
    "plakalshchitsa",
    "kurgannik",
    "volk",
    "vepr",
    "medved",
    "voronyo",
    "magistr",
    "nekromant",
    "khozyain",
];

/// What the sky and the earth do over a battle (a road on the map can bring it): nothing, a thunderstorm — lightning
/// from the sky, drawn to iron; an earthquake — the ground splits across the field; the night — shooters see only
/// what burns or glows past three cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Weather {
    #[default]
    Clear,
    Storm,
    Quake,
    Night,
}

impl Weather {
    pub fn key(self) -> &'static str {
        match self {
            Weather::Clear => "clear",
            Weather::Storm => "storm",
            Weather::Quake => "quake",
            Weather::Night => "night",
        }
    }
}

/// Abilities with a condition.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ability {
    /// Every `every` rounds, instead of the normal attack: area blow on a cell and its neighbours (Мортира).
    Volley { every: u32, die: u32, bonus: i32, dmg: Dmg },
    /// Every `every` rounds: mend the most damaged adjacent golem (Ремонт).
    Repair { every: u32, amount: i32 },
    /// Every `every` rounds, instead of the normal attack: one bolt within `range`
    /// (Грозовая катушка: range 1; Голова-катапульта: range 3).
    Bolt { every: u32, die: u32, bonus: i32, dmg: Dmg, range: u32 },
    /// The melee blow also hits a second adjacent enemy (Кистень).
    Flail,
    /// The first `n` damaging blows of the battle are absorbed (Броневые листы).
    Plates(u32),
    /// Ranged unit with an enemy adjacent fires at up to 3 adjacent enemies at full power (Картечь).
    PointBlank,
    /// Once per round takes a blow meant for an adjacent allied golem (Перехват).
    Intercept,
    /// Every `every` rounds, instead of attacking: adjacent enemies miss next round (Светляк).
    Flash { every: u32 },
    /// Every `every` rounds, instead of attacking: sticky poison on an enemy within its range — glued to its
    /// cell next round (it can hit, it can't walk; machines too) and `1–die` poison (not machines) (Паук-плевун).
    Spit { every: u32, die: u32 },
    /// Every `every` rounds: `n` larvae (workers) hatch next to it; they act from the next round (Матка).
    Brood { every: u32, n: u32 },
    /// Every `every` rounds: marks the most dangerous enemy; allies who reach it hit it first, and while the Hive Mind
    /// lives their blows find where its armor parts — the armor holds none of them (Разум улья).
    Mark { every: u32 },
    /// Every `every` rounds, instead of the spell: an adjacent allied golem hits twice as hard this round (Перегрузка).
    Overload { every: u32 },
    /// Every `every` rounds, instead of the spell: a fireball within `range` — the cell and its neighbours,
    /// fire, sets them burning (Огненный шар).
    Fireball { every: u32, die: u32, bonus: i32, range: u32 },
    /// Every `every` rounds, instead of attacking: a blunt blow on every enemy within `radius`; the small ones (size
    /// 1–2) that take damage are stunned for their next attack (Сотрясение, Отец колосса).
    Quake { every: u32, die: u32, bonus: i32, radius: u32 },
    /// As the battle begins: the modules of allied golems within two cells a level stronger — a round sooner, a die
    /// bigger (Аугменты, Изобретатель).
    Augment,
    /// Every `every` rounds (besides attacking): an allied golem within two cells gets a module at random until the
    /// battle ends (Маньяк).
    Tinker { every: u32 },
    /// Бросок титана (Отец колосса): every `every` rounds, instead of his blow, he grabs the biggest enemy beside him (up
    /// to size 5) and hurls it into the thickest of its own within `range` cells: it takes 3–12 blunt, everyone of its
    /// side round where it lands 1–6, the small ones stunned.
    Hurl { every: u32, range: u32 },
    /// Чертёж (Зодчий): as the battle begins `n` wall segments rise in front of his army — two by two with a gap of two
    /// between, corridors for the enemy; while a wall stands his army waits behind them (Гарнизон) and steps out only
    /// to an enemy within 3 cells (up to round 10); a shot at one beside a wall of his does half (Укрытие).
    Blueprint { n: u32 },
    /// Кладка стены (Каменщик): every `every` rounds, instead of his blow, lays a wall segment beside him on the enemy's
    /// side — between him and the nearest enemy, never beside or behind him (at most 3 a battle), once an enemy is
    /// within 8 cells — under its nose too.
    Lay { every: u32 },
    /// Подмена (Разум улья): every `every` rounds (besides his blow) he swaps places in the minds of two: the enemy's
    /// shooter or leader safest behind its line and a body of his own in the thick of the swarm — the shooter wakes up
    /// among the swarm, dazed (it skips its next blow), the body stands at the enemy's back.
    Swap { every: u32 },
    /// Глотает целиком (Пожиратель): every `every` rounds, instead of his bite, he swallows an enemy beside him smaller
    /// than himself, whole. Inside it is digested — 1–6 a round, +2 for each stage of his growth, past its armor — and it
    /// strikes him from within, past his. Digested, it is his meal; he falls — it bursts out of him, dazed.
    Swallow { every: u32 },
    /// Пандемия (Чума, her run's rule): as the battle begins, `n` bodies of the enemy are infected already.
    Pandemic { n: u32 },
    /// Подъём мёртвых (the Necromancer): every `every` rounds, instead of his spell, up to `n` of the fallen within four
    /// cells — of either side — rise as skeletons of his.
    Raise { every: u32, n: u32 },
    /// Зов чащи (the Master of the Thicket): every `every` rounds `n` wolves come out of the woods behind the enemy.
    Call { every: u32, n: u32 },
    // ---- the Foundry's weapons (finds.ron)
    /// Плечевая турель: a small gun on the shoulder, its own weapon — every round, before anyone strikes and besides
    /// the golem's own blow, a shot `1–die` piercing at the enemy nearest within `range` (close ones too).
    Turret { die: u32, range: u32 },
    /// Клешня на плече: every `every` rounds, besides its blow, it grabs an enemy beside it smaller than itself (the
    /// one that strikes hardest) and holds it till the next grab: while held (beside it, alive) that one strikes no
    /// blow, walks nowhere and is squeezed for 1–6 crushing a round.
    Claw { every: u32 },
    /// Ракетный короб (on the back): every `every` rounds, besides its blow, a rocket at the thickest of the enemy
    /// within `range` (2 cells off at least): fire `1–die + bonus` on the cell and round it, sets them burning.
    Rockets { every: u32, die: u32, bonus: i32, range: u32 },
    /// Гарпун: every `every` rounds, besides its blow, it harpoons the enemy within `range` that strikes hardest (2
    /// cells off at least, not bigger than itself), drags it to its side — onto itself, off the frail ones — dazed (it
    /// loses its next blow), and strikes it there with its blow.
    Harpoon { every: u32, range: u32 },
    /// Пневмомолот: every `every` rounds its blow is a pile-drive — three times as hard, it stuns the one struck and
    /// knocks it back (Кегли: into those behind it); what the fallen one did not need goes on into the enemy behind it,
    /// three at most (a plain blow already fells the small ones: tripled, it was all spent on one).
    Piledriver { every: u32 },
    /// Магнит (a Forge's): every `every` rounds, besides its blow, it pulls the enemies within 3 cells up to it — those
    /// in the air come down, stunned; `repel` (its third level, Отталкивание): when three or more enemies stand beside
    /// it, it throws them all back, every round.
    Magnet { every: u32, repel: bool },
    // ---- the frame pools' modules (CONCEPT.md, «Пулы модулей по фреймам»)
    /// Цепная молния (a Sage's): his spell leaps on as a chain — from the one struck to the nearest enemy within 2
    /// cells of it not struck yet, and on from that one: `n` more, half each (without it a spell leaps to two beside
    /// the target).
    Lightning { n: u32 },
    /// Разряд в землю (a Sage's): every `every` rounds, instead of his spell, a jolt through the ground — every enemy
    /// within `radius` cells stunned and struck 1–4 lightning (not those in the air).
    Discharge { every: u32, radius: u32 },
    /// Огненная стена (a Sage's): once a battle, instead of his spell, a wall of fire `cells` long across the way of
    /// the enemy he would strike, under its feet — it burns 3 rounds, and whoever stands in it burns.
    Firewall { cells: u32 },
    /// Раскалённые клинки (a Sage's): every `every` rounds, besides his spell, the golem beside him that strikes
    /// hardest sets alight all it strikes this round.
    Blades { every: u32 },
    /// Паровой свисток (a Forge's): every `every` rounds, besides its blow, a shriek — every enemy within `radius`
    /// cells tests its morale against 1–`die`.
    Whistle { every: u32, die: u32, radius: u32 },
    /// Пасть топки (a Forge's): every `every` rounds, instead of its blow, it breathes fire 2 cells ahead, at the
    /// enemies before it toward the nearest: 1–`die` fire each, set alight. Doused, it is silent.
    Breath { every: u32, die: u32 },
    /// Бомба с фитилём (a Gun's): every `every` rounds, instead of its shot, a bomb onto the cell of the enemy it would
    /// shoot; the fuse hisses 2 rounds, then it bursts — fire `1–die + bonus` on whoever stands on the cell and beside
    /// it, set alight, and the cell burns.
    Bomb { every: u32, die: u32, bonus: i32 },
    /// Маслёнка (a Mechanic's): every `every` rounds he oils the golem beside him that strikes hardest — next round it
    /// acts first of all.
    Grease { every: u32 },
    /// Сварка (a Mechanic's): every `every` rounds he welds up the most damaged golem beside him, `amount`, and the
    /// sparks burn the enemies beside that one, 1–4 fire.
    Weld { every: u32, amount: i32 },
    /// Масляный бак (a Mechanic's): every `every` rounds he douses the nearest enemy within 4 cells not doused yet with
    /// oil — it burns twice as hard to the battle's end, and the oil under it catches from it.
    OilTank { every: u32 },
    /// Кран (a Mechanic's): `n` times a battle a golem of his side falling beside him is caught — back on its feet at
    /// once with a quarter of its health (a level: one catch more).
    Hoist { n: u32 },
    /// Захват (the Hive Mind's summit): every `every` rounds the strongest enemy within 4 cells of him (not a boss, not
    /// the dead, not a building) is his — it fights for the swarm till its wave is broken.
    Capture { every: u32 },
    /// Подносчик плит (the Father's plate-bearer): every `every` rounds, within `RETINUE` cells of its side's leader, it
    /// bolts a plate on him — a whole blow taken — up to `PLATED_MOST` plates on him.
    Plating { every: u32 },
    /// Пси-клещ (the Hive Mind's): every `every` rounds the nearest enemy within `range` is muddled — it strikes its own.
    Muddle { every: u32, range: i32 },
}

impl Ability {
    /// Two of one kind put together (a leader grown twice the same way): the better of each number, so the second
    /// growth adds to the first rather than taking its place.
    pub fn stronger(self, other: Ability) -> Ability {
        use Ability::*;
        match (self, other) {
            (Brood { every: a, n: x }, Brood { every: b, n: y }) => Brood { every: a.min(b), n: x.max(y) },
            (Mark { every: a }, Mark { every: b }) => Mark { every: a.min(b) },
            (Tinker { every: a }, Tinker { every: b }) => Tinker { every: a.min(b) },
            (Quake { every: a, die: d, bonus: x, radius: r }, Quake { every: b, die: e, bonus: y, radius: q }) => {
                Quake { every: a.min(b), die: d.max(e), bonus: x.max(y), radius: r.max(q) }
            }
            (Hurl { every: a, range: r }, Hurl { every: b, range: q }) => Hurl { every: a.min(b), range: r.max(q) },
            (Blueprint { n: a }, Blueprint { n: b }) => Blueprint { n: a.max(b) },
            (Swap { every: a }, Swap { every: b }) => Swap { every: a.min(b) },
            (Swallow { every: a }, Swallow { every: b }) => Swallow { every: a.min(b) },
            (Pandemic { n: a }, Pandemic { n: b }) => Pandemic { n: a.max(b) },
            (Raise { every: a, n: x }, Raise { every: b, n: y }) => Raise { every: a.min(b), n: x.max(y) },
            (Call { every: a, n: x }, Call { every: b, n: y }) => Call { every: a.min(b), n: x.max(y) },
            (_, o) => o,
        }
    }

    /// A module a level stronger: a round sooner and a die bigger (more mended, one more plate); the same when it has
    /// no numbers to raise.
    pub fn level_up(self) -> Ability {
        use Ability::*;
        let sooner = |e: u32| e.saturating_sub(1).max(1);
        match self {
            Volley { every, die, bonus, dmg } => Volley { every: sooner(every), die: die + 2, bonus, dmg },
            Bolt { every, die, bonus, dmg, range } => Bolt { every: sooner(every), die: die + 2, bonus, dmg, range },
            Repair { every, amount } => Repair { every: sooner(every), amount: amount + 2 },
            Overload { every } => Overload { every: sooner(every) },
            Fireball { every, die, bonus, range } => Fireball { every: sooner(every), die: die + 2, bonus, range },
            Plates(n) => Plates(n + 1),
            Turret { die, range } => Turret { die: die + 2, range },
            Claw { every } => Claw { every: sooner(every) },
            Rockets { every, die, bonus, range } => Rockets { every: sooner(every), die: die + 2, bonus, range },
            Harpoon { every, range } => Harpoon { every: sooner(every).max(2), range },
            // a pile-drive every round would be the golem's every blow doubled: once in two at most
            Piledriver { every } => Piledriver { every: sooner(every).max(2) },
            // II: every 2nd round; III: Отталкивание
            Magnet { every, repel } => if every > 2 { Magnet { every: every - 1, repel } } else { Magnet { every, repel: true } },
            // the frame pools': a chain a leap longer, a wall two cells longer; the jolt every 2nd round, then (III)
            // two cells round
            Lightning { n } => Lightning { n: n + 1 },
            Discharge { every, radius } => if every > 2 { Discharge { every: every - 1, radius } } else { Discharge { every, radius: 2 } },
            Firewall { cells } => Firewall { cells: cells + 2 },
            Blades { every } => Blades { every: sooner(every) },
            Whistle { every, die, radius } => Whistle { every: sooner(every), die: die + 2, radius },
            Breath { every, die } => Breath { every: sooner(every), die: die + 2 },
            Bomb { every, die, bonus } => Bomb { every: sooner(every).max(2), die: die + 2, bonus },
            Grease { every } => Grease { every: sooner(every) },
            Weld { every, amount } => Weld { every: sooner(every), amount: amount + 2 },
            OilTank { every } => OilTank { every: sooner(every) },
            Hoist { n } => Hoist { n: n + 1 },
            Plating { every } => Plating { every: sooner(every) },
            Muddle { every, range } => Muddle { every: sooner(every), range },
            other => other,
        }
    }

    /// Whether a level makes it stronger (else a level gives the body a harder blow instead).
    pub fn levels(&self) -> bool {
        self.level_up() != *self
    }

    /// How many rounds between its uses, for those used every so often.
    pub fn every(&self) -> Option<u32> {
        match *self {
            Ability::Volley { every, .. }
            | Ability::Repair { every, .. }
            | Ability::Bolt { every, .. }
            | Ability::Flash { every }
            | Ability::Spit { every, .. }
            | Ability::Brood { every, .. }
            | Ability::Mark { every }
            | Ability::Overload { every }
            | Ability::Fireball { every, .. }
            | Ability::Quake { every, .. }
            | Ability::Tinker { every }
            | Ability::Hurl { every, .. }
            | Ability::Lay { every }
            | Ability::Swap { every }
            | Ability::Swallow { every }
            | Ability::Raise { every, .. }
            | Ability::Call { every, .. }
            | Ability::Claw { every }
            | Ability::Rockets { every, .. }
            | Ability::Harpoon { every, .. }
            | Ability::Piledriver { every }
            | Ability::Magnet { every, .. }
            | Ability::Discharge { every, .. }
            | Ability::Blades { every }
            | Ability::Whistle { every, .. }
            | Ability::Breath { every, .. }
            | Ability::Bomb { every, .. }
            | Ability::Grease { every }
            | Ability::Weld { every, .. }
            | Ability::OilTank { every }
            | Ability::Capture { every }
            | Ability::Plating { every }
            | Ability::Muddle { every, .. } => Some(every),
            _ => None,
        }
    }
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Template {
    pub name: std::borrow::Cow<'static, str>,
    pub size: u32,
    pub hp: i32,
    pub die: u32,
    pub bonus: i32,
    pub dmg: Dmg,
    pub init: u32,
    pub armor: i32,
    pub morale: u32,
    pub speed: u32,
    pub range: u32,
    pub armor_type: ArmorType,
    pub golem: bool,
    pub traits: Traits,
    pub abilities: Vec<Ability>,
    /// The modules put on it (finds.ron keys) with their levels I–III: only for the picture (its modules shown on it
    /// in battle); what they give is already in the numbers, traits and abilities above.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mods: Vec<(String, u8)>,
}

impl Trait {
    /// Which kind of trait it is, whatever its numbers: the tag byte of a `repr(u8)` enum.
    #[inline]
    pub fn kind(&self) -> u8 {
        // SAFETY: a `repr(u8)` enum, with fields or without, begins with its `u8` tag (the primitive representation)
        unsafe { *(self as *const Self as *const u8) }
    }
}

/// A body's traits, with a mask of the kinds among them: most lookups ask for a trait the body lacks, and the mask
/// answers those without going through the list (a swarm body's copies of its mutations run to twenty and more; the
/// lookups were a seventh of a defense's time). Reads as a slice; every change goes through its methods, which keep
/// the mask.
#[derive(Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Vec<Trait>", into = "Vec<Trait>")]
pub struct Traits {
    list: Vec<Trait>,
    mask: [u64; 4],
}

impl Traits {
    #[inline]
    fn bit(t: &Trait) -> (usize, u64) {
        let k = t.kind() as usize;
        (k >> 6, 1 << (k & 63))
    }

    fn remask(&mut self) {
        self.mask = [0; 4];
        for t in &self.list {
            let (w, b) = Self::bit(t);
            self.mask[w] |= b;
        }
    }

    #[inline]
    pub fn contains(&self, t: &Trait) -> bool {
        let (w, b) = Self::bit(t);
        self.mask[w] & b != 0 && self.list.contains(t)
    }

    /// Whether one of this kind is among them, whatever its numbers.
    #[inline]
    pub fn has_kind(&self, t: &Trait) -> bool {
        let (w, b) = Self::bit(t);
        self.mask[w] & b != 0
    }

    pub fn push(&mut self, t: Trait) {
        let (w, b) = Self::bit(&t);
        self.mask[w] |= b;
        self.list.push(t);
    }

    pub fn retain(&mut self, f: impl FnMut(&Trait) -> bool) {
        self.list.retain(f);
        self.remask();
    }

    pub fn clear(&mut self) {
        self.list.clear();
        self.mask = [0; 4];
    }

    /// Change the list as a `Vec` (the mask is made again after).
    pub fn edit<R>(&mut self, f: impl FnOnce(&mut Vec<Trait>) -> R) -> R {
        let r = f(&mut self.list);
        self.remask();
        r
    }
}

/// Printed as the list alone (the data's snapshot, tests/data_snapshot.txt, reads it so).
impl std::fmt::Debug for Traits {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.list.fmt(f)
    }
}

impl std::ops::Deref for Traits {
    type Target = [Trait];
    fn deref(&self) -> &[Trait] {
        &self.list
    }
}

impl From<Vec<Trait>> for Traits {
    fn from(list: Vec<Trait>) -> Self {
        let mut t = Traits { list, mask: [0; 4] };
        t.remask();
        t
    }
}

impl From<Traits> for Vec<Trait> {
    fn from(t: Traits) -> Self {
        t.list
    }
}

impl<const N: usize> From<[Trait; N]> for Traits {
    fn from(a: [Trait; N]) -> Self {
        Vec::from(a).into()
    }
}

impl FromIterator<Trait> for Traits {
    fn from_iter<I: IntoIterator<Item = Trait>>(it: I) -> Self {
        it.into_iter().collect::<Vec<_>>().into()
    }
}

impl Extend<Trait> for Traits {
    fn extend<I: IntoIterator<Item = Trait>>(&mut self, it: I) {
        for t in it {
            self.push(t);
        }
    }
}

impl<'a> Extend<&'a Trait> for Traits {
    fn extend<I: IntoIterator<Item = &'a Trait>>(&mut self, it: I) {
        for t in it {
            self.push(*t);
        }
    }
}

impl<'a> IntoIterator for &'a Traits {
    type Item = &'a Trait;
    type IntoIter = std::slice::Iter<'a, Trait>;
    fn into_iter(self) -> Self::IntoIter {
        self.list.iter()
    }
}

impl IntoIterator for Traits {
    type Item = Trait;
    type IntoIter = std::vec::IntoIter<Trait>;
    fn into_iter(self) -> Self::IntoIter {
        self.list.into_iter()
    }
}

impl PartialEq<Vec<Trait>> for Traits {
    fn eq(&self, o: &Vec<Trait>) -> bool {
        &self.list == o
    }
}

impl Template {
    #[inline]
    pub fn has(&self, t: Trait) -> bool {
        self.traits.contains(&t)
    }

    /// How strong a habit is: the copies of it the body has (a swarm mutation's level), 0 without it.
    pub fn level(&self, t: Trait) -> u32 {
        self.traits.iter().filter(|x| **x == t).count() as u32
    }

    /// Whether it counts as its side's army: a midge cloud, a ghost of a mirage, a puppet machine, a wall and a building do not (a side of
    /// them alone has lost; they are not counted as fallen).
    pub fn is_army(&self) -> bool {
        !self.has(Trait::Cloud) && !self.has(Trait::Ghost) && !self.has(Trait::Puppet) && !self.has(Trait::Wall) && !self.has(Trait::Raised) && !self.has(Trait::Building)
    }

    pub fn fear(&self) -> Option<(u32, u32)> {
        self.traits.iter().find_map(|t| match t {
            Trait::Fear { die, radius } => Some((*die, *radius)),
            _ => None,
        })
    }

    /// Its construction module, if it has one (`Trait::Build`).
    pub fn build(&self) -> Option<Build> {
        self.traits.iter().find_map(|t| if let Trait::Build { b } = *t { Some(b) } else { None })
    }

    pub fn has_ability(&self, pred: impl Fn(&Ability) -> bool) -> bool {
        self.abilities.iter().any(pred)
    }

    pub fn with(mut self, a: Ability) -> Self {
        self.abilities.push(a);
        self
    }

    pub fn with_trait(mut self, t: Trait) -> Self {
        self.traits.push(t);
        self
    }

    /// The Inventor's frames: one size smaller (a leadership point cheaper), −1 to the damage bonus.
    pub fn smaller(mut self) -> Self {
        self.size -= 1;
        self.bonus -= 1;
        self
    }

    pub fn morale_eff(&self) -> u32 {
        if self.has(Trait::Mindless) || self.has(Trait::Undead) {
            99
        } else {
            self.morale
        }
    }
}

/// Damage that gets through: vulnerability, stun, armor (halved by Пробивной), resistance,
/// elemental resistance, metal conducting lightning. The order of docs/CONCEPT.md.
pub fn mitigate(raw: i32, dmg: Dmg, t: &Template, armor_now: i32, stunned: bool, probivnoy: bool) -> i32 {
    let at = t.armor_type;
    if at.immune(dmg) || (dmg == Dmg::Poison && (t.has(Trait::PoisonImmune) || t.has(Trait::Undead))) {
        return 0;
    }
    let mut d = raw;
    if at.weak_to(dmg) {
        d *= 2;
    }
    if stunned {
        d += 1;
    }
    if dmg == Dmg::Fire && t.has(Trait::Cloud) {
        d *= 3;
    }
    if dmg != Dmg::Fire && dmg != Dmg::Poison {
        let mut arm = armor_now.max(0);
        if probivnoy {
            arm /= 2;
        }
        d -= arm;
    }
    if d <= 0 {
        return 0;
    }
    if at.resists(dmg) {
        d /= 2;
    }
    if dmg == Dmg::Fire && t.has(Trait::FireResist75) {
        d = (d / 4).max(1);
    }
    // the dead burn: dry bones and old flesh
    if dmg == Dmg::Fire && t.has(Trait::Undead) {
        d *= 2;
    }
    if dmg == Dmg::Shock && at.metal() {
        d = d * 3 / 2;
    }
    d.max(0)
}
