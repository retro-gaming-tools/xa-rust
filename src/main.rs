#![windows_subsystem = "windows"]

use recomp_runtime::{loader, GuestFn};

static MODULES: &[loader::Module] = &[
    loader::Module { file: "XA_3DFX.EXE", base: 0x1000000, sha256: "c24019dfd7641911cc090f58d0cd663772394d44cd770be4e5bed8969cc7e67b", code: "c4ab164dfb380af954ebe6b318c6daf1c719762da3f2d9edaee59cccf214239f", pointers: "653db14645c9ef52875c2123aecceefe90ad565073dad426b8f69f00cc826d7b", program: true, name: "version 1.23 (patched)" },
    loader::Module { file: "XA_3DFX.EXE@1.1", base: 0x2000000, sha256: "7abb3557fa36c5425e6b6f5cf2d630609e3c4edce229cd20d84bd5bb7aa224bb", code: "7af15cb515ac9f3cd615399833024e847a98a0668ed85bea9a8be0f3ffdf5137", pointers: "5b42274802f360e246fffd53512efae3211749ac98dff94b513d4fe9ae394f61", program: true, name: "English CD 1.1.0" },
    loader::Module { file: "XA.EXE", base: 0x3000000, sha256: "952c865f2fcbb0abf1f7ecdb3f9e0433f0db837cf92381c3e97bd5395eeb35fb", code: "bd90f7a94c88b4aa7c56d71eccd2b5af4aa4b0853ed5d887d2bc9be1d1ba0233", pointers: "0ab6a7c6fbc9ec30455a0277bbb473189d813edbbf83354c0256a4558210df00", program: true, name: "version 1.22 (patched)" },
    loader::Module { file: "XA.EXE@1.1", base: 0x4000000, sha256: "746bb06b1a1ac1e7ea15a1b64ccdb469048ecfd6084d6cec810a25c139519a7c", code: "a702f1ea3f586b539fd1fd46f126d05e736693d9c7c135fb3d21ceebaa45c596", pointers: "9f45c09e639d09bd7e0d702eb7918877912e4c93588b246f53b0bcc27e54aaea", program: true, name: "English CD 1.1.0" },
    loader::Module { file: "XA.EXE@de", base: 0x5000000, sha256: "e69a049251c8ade591adb5e5ee02fed8b05d3313ba86ab4e6cd02408fbefd725", code: "30b4c73a4c46ac9a9c101d9237218d1475ddd6bfb87f3dae35394cadeb8126cc", pointers: "afaecc244e4f16c3ee86c6999417ea7b0a8397dc34c2ccabaab9a04fbacf9e86", program: true, name: "German CD 1.0.1" },
    loader::Module { file: "XA_3DFX.EXE@de", base: 0x6000000, sha256: "24f23a78015595cd8b53c04e3a3bf96a48d055f18fc0c29faecc6df1c947f000", code: "58d068c9425667a180935b9b19cb81eee9c45694a083e00b0a63eed5b9ad54d7", pointers: "9759a88e8f84205c54b45c8ce2b119af8a058e7fa90f8ed93f33005eb6510c45", program: true, name: "German 3dfx patch 1.1.0" },
];

/// Each program's functions, from its own crate.
static TABLES: &[&[(u32, GuestFn)]] = &[
    extreme_assault_code_xa_3dfx::TABLE,
    extreme_assault_code_xa_3dfx_1_1::TABLE,
    extreme_assault_code_xa::TABLE,
    extreme_assault_code_xa_1_1::TABLE,
    extreme_assault_code_xa_de::TABLE,
    extreme_assault_code_xa_3dfx_de::TABLE,
];

static GAME: loader::Game = loader::Game {
    title: "Extreme Assault",
    version: include_str!("../VERSION").trim_ascii(),
    needs: "Extreme Assault by Blue Byte: the English CD (version E 1.1.0), the German CD (R 1.0.1), or a copy patched to version 1.23",
    command: "XA_3DFX.EXE",
    switches: &[("forbid16bitcolor", 0x0, "advanced: Only 256-colour modes"), ("forbidhires", 0x0, "advanced: Only low resolutions"), ("forbidautoalloc", 0x0, "advanced: Fixed texture memory")],
    renderers: &[("XA_3DFX.EXE", "Glide"), ("XA.EXE", "Software")],
    languages: &[],
    mods: &[],
    modules: MODULES,
    tables: TABLES,
    icon: include_bytes!("../icon.rgba"),
    music: &[],
    registry: &[],
    cd: "EXTREME",
    install: &["EXTREME/ROOT", "EXTREME"],
    cd_tracks: &[0, 77466, 91657, 104482, 115112, 129533, 143062, 156293, 169805, 186273, 205881, 222628, 238577, 246942, 254289, 255151, 263708, 264650, 280577, 282047, 296689],
    normal_exits: &[39],
};

fn main() {
    loader::run(&GAME);
}
