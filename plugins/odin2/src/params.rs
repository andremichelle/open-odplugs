//! The values and their places in schema.json. Made from the original's parameters.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Read {
    Linear(f32, f32),
    /// The exponent, `min` and `max`.
    Power(f32, f32, f32),
    Whole(i32, i32),
    Switch,
    /// A field that is no parameter.
    Plain,
    /// A field with so many whole numbers.
    Array(usize)
}

use Read::*;

pub const COUNT: usize = 1238;

/// The keys of the group and of the field, how it is read, and its index among the values.
pub const ENTRIES: [(u16, u16, Read, usize); 425] = [
    (10, 1, Plain, 0), (10, 2, Whole(-4, 4), 1), (10, 3, Whole(-12, 12), 2), (10, 4, Linear(-50.0, 50.0), 3),
    (10, 5, Linear(-60.0, 12.0), 4), (10, 6, Switch, 5), (10, 7, Switch, 6), (10, 8, Plain, 7),
    (10, 9, Linear(0.0, 1.0), 8), (10, 10, Linear(0.0, 1.0), 9), (10, 11, Plain, 10), (10, 12, Linear(0.0, 1.0), 11),
    (10, 13, Linear(-1.0, 1.0), 12), (10, 14, Plain, 13), (10, 15, Linear(0.0, 1.0), 14),
    (10, 16, Linear(0.0, 1.0), 15), (10, 17, Linear(0.0, 1.0), 16), (10, 18, Plain, 17), (10, 19, Plain, 18),
    (10, 20, Plain, 19), (10, 21, Plain, 20), (10, 22, Linear(0.0, 1.0), 21), (10, 23, Linear(0.0, 1.0), 22),
    (10, 24, Plain, 23), (10, 25, Switch, 24), (10, 26, Switch, 25), (10, 27, Power(2.8249, 1.0, 100.0), 26),
    (10, 28, Whole(-12, 12), 27), (10, 29, Whole(-12, 12), 28), (10, 30, Whole(-12, 12), 29), (10, 31, Switch, 30),
    (10, 32, Plain, 31), (10, 33, Plain, 32), (10, 34, Plain, 33), (10, 35, Plain, 34),
    (10, 36, Linear(0.0, 1.0), 35), (10, 37, Switch, 36), (10, 38, Power(4.0, 80.0, 18000.0), 37),
    (10, 39, Power(4.0, 80.0, 18000.0), 38), (10, 40, Array(193), 39), (10, 41, Array(32), 232),
    (10, 42, Array(49), 264), (11, 1, Plain, 313), (11, 2, Whole(-4, 4), 314), (11, 3, Whole(-12, 12), 315),
    (11, 4, Linear(-50.0, 50.0), 316), (11, 5, Linear(-60.0, 12.0), 317), (11, 6, Switch, 318), (11, 7, Switch, 319),
    (11, 8, Plain, 320), (11, 9, Linear(0.0, 1.0), 321), (11, 10, Linear(0.0, 1.0), 322), (11, 11, Plain, 323),
    (11, 12, Linear(0.0, 1.0), 324), (11, 13, Linear(-1.0, 1.0), 325), (11, 14, Plain, 326),
    (11, 15, Linear(0.0, 1.0), 327), (11, 16, Linear(0.0, 1.0), 328), (11, 17, Linear(0.0, 1.0), 329),
    (11, 18, Plain, 330), (11, 19, Plain, 331), (11, 20, Plain, 332), (11, 21, Plain, 333),
    (11, 22, Linear(0.0, 1.0), 334), (11, 23, Linear(0.0, 1.0), 335), (11, 24, Plain, 336), (11, 25, Switch, 337),
    (11, 26, Switch, 338), (11, 27, Power(2.8249, 1.0, 100.0), 339), (11, 28, Whole(-12, 12), 340),
    (11, 29, Whole(-12, 12), 341), (11, 30, Whole(-12, 12), 342), (11, 31, Switch, 343), (11, 32, Plain, 344),
    (11, 33, Plain, 345), (11, 34, Plain, 346), (11, 35, Plain, 347), (11, 36, Linear(0.0, 1.0), 348),
    (11, 37, Switch, 349), (11, 38, Power(4.0, 80.0, 18000.0), 350), (11, 39, Power(4.0, 80.0, 18000.0), 351),
    (11, 40, Array(193), 352), (11, 41, Array(32), 545), (11, 42, Array(49), 577), (12, 1, Plain, 626),
    (12, 2, Whole(-4, 4), 627), (12, 3, Whole(-12, 12), 628), (12, 4, Linear(-50.0, 50.0), 629),
    (12, 5, Linear(-60.0, 12.0), 630), (12, 6, Switch, 631), (12, 7, Switch, 632), (12, 8, Plain, 633),
    (12, 9, Linear(0.0, 1.0), 634), (12, 10, Linear(0.0, 1.0), 635), (12, 11, Plain, 636),
    (12, 12, Linear(0.0, 1.0), 637), (12, 13, Linear(-1.0, 1.0), 638), (12, 14, Plain, 639),
    (12, 15, Linear(0.0, 1.0), 640), (12, 16, Linear(0.0, 1.0), 641), (12, 17, Linear(0.0, 1.0), 642),
    (12, 18, Plain, 643), (12, 19, Plain, 644), (12, 20, Plain, 645), (12, 21, Plain, 646),
    (12, 22, Linear(0.0, 1.0), 647), (12, 23, Linear(0.0, 1.0), 648), (12, 24, Plain, 649), (12, 25, Switch, 650),
    (12, 26, Switch, 651), (12, 27, Power(2.8249, 1.0, 100.0), 652), (12, 28, Whole(-12, 12), 653),
    (12, 29, Whole(-12, 12), 654), (12, 30, Whole(-12, 12), 655), (12, 31, Switch, 656), (12, 32, Plain, 657),
    (12, 33, Plain, 658), (12, 34, Plain, 659), (12, 35, Plain, 660), (12, 36, Linear(0.0, 1.0), 661),
    (12, 37, Switch, 662), (12, 38, Power(4.0, 80.0, 18000.0), 663), (12, 39, Power(4.0, 80.0, 18000.0), 664),
    (12, 40, Array(193), 665), (12, 41, Array(32), 858), (12, 42, Array(49), 890), (13, 1, Plain, 939),
    (13, 2, Power(4.0, 20.0, 20000.0), 940), (13, 3, Linear(0.0, 1.0), 941), (13, 4, Linear(0.0, 1.0), 942),
    (13, 5, Linear(-1.0, 1.0), 943), (13, 6, Linear(0.0, 1.0), 944), (13, 7, Linear(-60.0, 12.0), 945),
    (13, 8, Linear(0.0, 1.0), 946), (13, 9, Linear(-1.0, 1.0), 947), (13, 10, Linear(0.0, 1.0), 948),
    (13, 11, Plain, 949), (13, 12, Plain, 950), (13, 13, Plain, 951), (13, 14, Linear(0.0, 1.0), 952),
    (13, 15, Switch, 953), (13, 16, Switch, 954), (13, 17, Switch, 955), (14, 1, Plain, 956),
    (14, 2, Power(4.0, 20.0, 20000.0), 957), (14, 3, Linear(0.0, 1.0), 958), (14, 4, Linear(0.0, 1.0), 959),
    (14, 5, Linear(-1.0, 1.0), 960), (14, 6, Linear(0.0, 1.0), 961), (14, 7, Linear(-60.0, 12.0), 962),
    (14, 8, Linear(0.0, 1.0), 963), (14, 9, Linear(-1.0, 1.0), 964), (14, 10, Linear(0.0, 1.0), 965),
    (14, 11, Plain, 966), (14, 12, Plain, 967), (14, 13, Plain, 968), (14, 14, Linear(0.0, 1.0), 969),
    (14, 15, Switch, 970), (14, 16, Switch, 971), (14, 17, Switch, 972), (14, 18, Switch, 973), (15, 1, Plain, 974),
    (15, 2, Power(4.0, 20.0, 20000.0), 975), (15, 3, Linear(0.0, 1.0), 976), (15, 4, Linear(0.0, 1.0), 977),
    (15, 5, Linear(-1.0, 1.0), 978), (15, 6, Linear(0.0, 1.0), 979), (15, 7, Linear(-60.0, 12.0), 980),
    (15, 8, Linear(0.0, 1.0), 981), (15, 9, Linear(-1.0, 1.0), 982), (15, 10, Linear(0.0, 1.0), 983),
    (15, 11, Plain, 984), (15, 12, Plain, 985), (15, 13, Plain, 986), (15, 14, Linear(0.0, 1.0), 987),
    (16, 1, Switch, 988), (16, 2, Switch, 989), (16, 3, Linear(0.0, 1.0), 990), (16, 4, Linear(-30.0, 12.0), 991),
    (16, 5, Linear(-1.0, 1.0), 992), (17, 1, Switch, 993), (17, 2, Plain, 994), (17, 3, Linear(0.0, 1.0), 995),
    (17, 4, Linear(0.0, 1.0), 996), (18, 1, Power(3.3234, 0.001, 10.0), 997),
    (18, 2, Power(3.3234, 0.001, 10.0), 998), (18, 3, Power(1.737, 0.0, 1.0), 999),
    (18, 4, Power(3.3234, 0.001, 10.0), 1000), (18, 5, Switch, 1001), (19, 1, Power(3.3234, 0.001, 10.0), 1002),
    (19, 2, Power(3.3234, 0.001, 10.0), 1003), (19, 3, Power(1.737, 0.0, 1.0), 1004),
    (19, 4, Power(3.3234, 0.001, 10.0), 1005), (19, 5, Switch, 1006), (20, 1, Power(3.3234, 0.001, 10.0), 1007),
    (20, 2, Power(3.3234, 0.001, 10.0), 1008), (20, 3, Power(1.737, 0.0, 1.0), 1009),
    (20, 4, Power(3.3234, 0.001, 10.0), 1010), (20, 5, Switch, 1011), (21, 1, Power(3.3234, 0.001, 10.0), 1012),
    (21, 2, Power(3.3234, 0.001, 10.0), 1013), (21, 3, Power(1.737, 0.0, 1.0), 1014),
    (21, 4, Power(3.3234, 0.001, 10.0), 1015), (21, 5, Switch, 1016), (22, 1, Plain, 1017),
    (22, 2, Power(5.0813, 0.05, 100.0), 1018), (22, 3, Switch, 1019), (22, 4, Switch, 1020), (22, 5, Plain, 1021),
    (22, 6, Plain, 1022), (23, 1, Plain, 1023), (23, 2, Power(5.0813, 0.05, 100.0), 1024), (23, 3, Switch, 1025),
    (23, 4, Switch, 1026), (23, 5, Plain, 1027), (23, 6, Plain, 1028), (24, 1, Plain, 1029),
    (24, 2, Power(5.0813, 0.05, 100.0), 1030), (24, 3, Switch, 1031), (24, 4, Switch, 1032), (24, 5, Plain, 1033),
    (24, 6, Plain, 1034), (25, 1, Plain, 1035), (25, 2, Power(5.0813, 0.05, 100.0), 1036), (25, 3, Switch, 1037),
    (25, 4, Switch, 1038), (25, 5, Plain, 1039), (25, 6, Plain, 1040), (26, 1, Switch, 1041), (26, 2, Plain, 1042),
    (26, 3, Power(1.5949, 0.01, 3.0), 1043), (26, 4, Linear(0.0, 1.0), 1044),
    (26, 5, Power(4.0, 80.0, 18000.0), 1045), (26, 6, Linear(0.0, 1.0), 1046), (26, 7, Linear(0.0, 1.0), 1047),
    (26, 8, Linear(0.0, 1.0), 1048), (26, 9, Switch, 1049), (26, 10, Switch, 1050), (26, 11, Plain, 1051),
    (26, 12, Plain, 1052), (27, 1, Switch, 1053), (27, 2, Plain, 1054), (27, 3, Switch, 1055),
    (27, 4, Power(4.7326, 0.05, 20.0), 1056), (27, 5, Linear(0.0, 1.0), 1057),
    (27, 6, Power(2.2477, 40.0, 8000.0), 1058), (27, 7, Linear(0.0, 1.0), 1059), (27, 8, Linear(0.0, 1.0), 1060),
    (27, 9, Switch, 1061), (27, 10, Plain, 1062), (27, 11, Plain, 1063), (28, 1, Switch, 1064), (28, 2, Plain, 1065),
    (28, 3, Switch, 1066), (28, 4, Power(4.7326, 0.05, 20.0), 1067), (28, 5, Linear(0.0, 1.0), 1068),
    (28, 6, Linear(-1.0, 1.0), 1069), (28, 7, Linear(0.0, 1.0), 1070), (28, 8, Switch, 1071), (28, 9, Plain, 1072),
    (28, 10, Plain, 1073), (29, 1, Switch, 1074), (29, 2, Plain, 1075), (29, 3, Switch, 1076),
    (29, 4, Power(4.7326, 0.05, 20.0), 1077), (29, 5, Linear(0.0, 1.0), 1078), (29, 6, Linear(-1.0, 1.0), 1079),
    (29, 7, Linear(0.0, 1.0), 1080), (29, 8, Switch, 1081), (29, 9, Plain, 1082), (29, 10, Plain, 1083),
    (30, 1, Switch, 1084), (30, 2, Plain, 1085), (30, 3, Linear(20.0, 80.0), 1086), (30, 4, Linear(1.0, 8.0), 1087),
    (30, 5, Power(4.0, 1500.0, 24000.0), 1088), (30, 6, Linear(-12.0, 12.0), 1089),
    (30, 7, Power(4.0, 100.0, 10000.0), 1090), (30, 8, Power(1.4286, 0.0, 1.0), 1091), (31, 1, Plain, 1092),
    (31, 2, Plain, 1093), (31, 3, Power(2.0, 0.0, 0.6), 1094), (31, 4, Linear(0.0, 1.0), 1095),
    (31, 5, Linear(0.0, 1.0), 1096), (31, 6, Plain, 1097), (31, 7, Linear(-1.0, 1.0), 1098),
    (31, 8, Linear(0.0, 1.0), 1099), (31, 9, Linear(0.0, 1.0), 1100), (31, 10, Linear(0.0, 1.0), 1101),
    (31, 11, Linear(-50.0, 12.0), 1102), (32, 1, Switch, 1103), (32, 2, Switch, 1104), (32, 3, Plain, 1105),
    (32, 4, Plain, 1106), (32, 5, Plain, 1107), (32, 6, Plain, 1108), (32, 7, Plain, 1109), (32, 8, Plain, 1110),
    (32, 9, Switch, 1111), (32, 10, Whole(-24, 24), 1112), (32, 11, Linear(-1.0, 1.0), 1113),
    (32, 12, Linear(-1.0, 1.0), 1114), (32, 13, Switch, 1115), (32, 14, Whole(-24, 24), 1116),
    (32, 15, Linear(-1.0, 1.0), 1117), (32, 16, Linear(-1.0, 1.0), 1118), (32, 17, Switch, 1119),
    (32, 18, Whole(-24, 24), 1120), (32, 19, Linear(-1.0, 1.0), 1121), (32, 20, Linear(-1.0, 1.0), 1122),
    (32, 21, Switch, 1123), (32, 22, Whole(-24, 24), 1124), (32, 23, Linear(-1.0, 1.0), 1125),
    (32, 24, Linear(-1.0, 1.0), 1126), (32, 25, Switch, 1127), (32, 26, Whole(-24, 24), 1128),
    (32, 27, Linear(-1.0, 1.0), 1129), (32, 28, Linear(-1.0, 1.0), 1130), (32, 29, Switch, 1131),
    (32, 30, Whole(-24, 24), 1132), (32, 31, Linear(-1.0, 1.0), 1133), (32, 32, Linear(-1.0, 1.0), 1134),
    (32, 33, Switch, 1135), (32, 34, Whole(-24, 24), 1136), (32, 35, Linear(-1.0, 1.0), 1137),
    (32, 36, Linear(-1.0, 1.0), 1138), (32, 37, Switch, 1139), (32, 38, Whole(-24, 24), 1140),
    (32, 39, Linear(-1.0, 1.0), 1141), (32, 40, Linear(-1.0, 1.0), 1142), (32, 41, Switch, 1143),
    (32, 42, Whole(-24, 24), 1144), (32, 43, Linear(-1.0, 1.0), 1145), (32, 44, Linear(-1.0, 1.0), 1146),
    (32, 45, Switch, 1147), (32, 46, Whole(-24, 24), 1148), (32, 47, Linear(-1.0, 1.0), 1149),
    (32, 48, Linear(-1.0, 1.0), 1150), (32, 49, Switch, 1151), (32, 50, Whole(-24, 24), 1152),
    (32, 51, Linear(-1.0, 1.0), 1153), (32, 52, Linear(-1.0, 1.0), 1154), (32, 53, Switch, 1155),
    (32, 54, Whole(-24, 24), 1156), (32, 55, Linear(-1.0, 1.0), 1157), (32, 56, Linear(-1.0, 1.0), 1158),
    (32, 57, Switch, 1159), (32, 58, Whole(-24, 24), 1160), (32, 59, Linear(-1.0, 1.0), 1161),
    (32, 60, Linear(-1.0, 1.0), 1162), (32, 61, Switch, 1163), (32, 62, Whole(-24, 24), 1164),
    (32, 63, Linear(-1.0, 1.0), 1165), (32, 64, Linear(-1.0, 1.0), 1166), (32, 65, Switch, 1167),
    (32, 66, Whole(-24, 24), 1168), (32, 67, Linear(-1.0, 1.0), 1169), (32, 68, Linear(-1.0, 1.0), 1170),
    (32, 69, Switch, 1171), (32, 70, Whole(-24, 24), 1172), (32, 71, Linear(-1.0, 1.0), 1173),
    (32, 72, Linear(-1.0, 1.0), 1174), (33, 1, Plain, 1175), (33, 2, Plain, 1176), (33, 3, Plain, 1177),
    (33, 4, Plain, 1178), (33, 5, Linear(-1.0, 1.0), 1179), (33, 6, Linear(-1.0, 1.0), 1180),
    (33, 7, Linear(-1.0, 1.0), 1181), (34, 1, Plain, 1182), (34, 2, Plain, 1183), (34, 3, Plain, 1184),
    (34, 4, Plain, 1185), (34, 5, Linear(-1.0, 1.0), 1186), (34, 6, Linear(-1.0, 1.0), 1187),
    (34, 7, Linear(-1.0, 1.0), 1188), (35, 1, Plain, 1189), (35, 2, Plain, 1190), (35, 3, Plain, 1191),
    (35, 4, Plain, 1192), (35, 5, Linear(-1.0, 1.0), 1193), (35, 6, Linear(-1.0, 1.0), 1194),
    (35, 7, Linear(-1.0, 1.0), 1195), (36, 1, Plain, 1196), (36, 2, Plain, 1197), (36, 3, Plain, 1198),
    (36, 4, Plain, 1199), (36, 5, Linear(-1.0, 1.0), 1200), (36, 6, Linear(-1.0, 1.0), 1201),
    (36, 7, Linear(-1.0, 1.0), 1202), (37, 1, Plain, 1203), (37, 2, Plain, 1204), (37, 3, Plain, 1205),
    (37, 4, Plain, 1206), (37, 5, Linear(-1.0, 1.0), 1207), (37, 6, Linear(-1.0, 1.0), 1208),
    (37, 7, Linear(-1.0, 1.0), 1209), (38, 1, Plain, 1210), (38, 2, Plain, 1211), (38, 3, Plain, 1212),
    (38, 4, Plain, 1213), (38, 5, Linear(-1.0, 1.0), 1214), (38, 6, Linear(-1.0, 1.0), 1215),
    (38, 7, Linear(-1.0, 1.0), 1216), (39, 1, Plain, 1217), (39, 2, Plain, 1218), (39, 3, Plain, 1219),
    (39, 4, Plain, 1220), (39, 5, Linear(-1.0, 1.0), 1221), (39, 6, Linear(-1.0, 1.0), 1222),
    (39, 7, Linear(-1.0, 1.0), 1223), (40, 1, Plain, 1224), (40, 2, Plain, 1225), (40, 3, Plain, 1226),
    (40, 4, Plain, 1227), (40, 5, Linear(-1.0, 1.0), 1228), (40, 6, Linear(-1.0, 1.0), 1229),
    (40, 7, Linear(-1.0, 1.0), 1230), (41, 1, Plain, 1231), (41, 2, Plain, 1232), (41, 3, Plain, 1233),
    (41, 4, Plain, 1234), (41, 5, Linear(-1.0, 1.0), 1235), (41, 6, Linear(-1.0, 1.0), 1236),
    (41, 7, Linear(-1.0, 1.0), 1237)
];

pub const OSCS: [usize; 3] = [0, 313, 626];
pub const FILTERS: [usize; 3] = [939, 956, 974];
pub const AMP: usize = 988;
pub const DISTORTION: usize = 993;
pub const LFOS: [usize; 4] = [1017, 1023, 1029, 1035];
pub const DELAY: usize = 1041;
pub const PHASER: usize = 1053;
pub const FLANGER: usize = 1064;
pub const CHORUS: usize = 1074;
pub const REVERB: usize = 1084;
pub const PLAY: usize = 1092;
pub const ARP: usize = 1103;
pub const ROWS: [usize; 9] = [1175, 1182, 1189, 1196, 1203, 1210, 1217, 1224, 1231];
pub const ENVELOPES: [usize; 4] = [997, 1002, 1007, 1012];

pub mod osc {
    pub const TYPE: usize = 0;
    pub const OCTAVE: usize = 1;
    pub const SEMITONE: usize = 2;
    pub const FINE: usize = 3;
    pub const VOLUME: usize = 4;
    pub const RESET: usize = 5;
    pub const SYNC: usize = 6;
    pub const WAVE: usize = 7;
    pub const PULSE_WIDTH: usize = 8;
    pub const DRIFT: usize = 9;
    pub const WAVETABLE: usize = 10;
    pub const POSITION: usize = 11;
    pub const POSITION_MOD: usize = 12;
    pub const POSITION_SOURCE: usize = 13;
    pub const MULTI_POSITION: usize = 14;
    pub const DETUNE: usize = 15;
    pub const SPREAD: usize = 16;
    pub const VECTOR_A: usize = 17;
    pub const VECTOR_B: usize = 18;
    pub const VECTOR_C: usize = 19;
    pub const VECTOR_D: usize = 20;
    pub const X: usize = 21;
    pub const Y: usize = 22;
    pub const CHIP_WAVE: usize = 23;
    pub const CHIP_NOISE: usize = 24;
    pub const ARP_ON: usize = 25;
    pub const ARP_SPEED: usize = 26;
    pub const STEP1: usize = 27;
    pub const STEP2: usize = 28;
    pub const STEP3: usize = 29;
    pub const STEP3_ON: usize = 30;
    pub const CARRIER_WAVE: usize = 31;
    pub const MODULATOR_WAVE: usize = 32;
    pub const CARRIER_RATIO: usize = 33;
    pub const MODULATOR_RATIO: usize = 34;
    pub const FM: usize = 35;
    pub const FM_EXPONENTIAL: usize = 36;
    pub const LOWPASS: usize = 37;
    pub const HIGHPASS: usize = 38;
    pub const WAVE_DRAW: usize = 39;
    pub const CHIP_DRAW: usize = 232;
    pub const SPEC_DRAW: usize = 264;
}

pub mod filter {
    pub const TYPE: usize = 0;
    pub const FREQUENCY: usize = 1;
    pub const RESONANCE: usize = 2;
    pub const VELOCITY: usize = 3;
    pub const ENVELOPE: usize = 4;
    pub const KEYBOARD: usize = 5;
    pub const GAIN: usize = 6;
    pub const SATURATION: usize = 7;
    pub const TRANSITION: usize = 8;
    pub const VOWELS: usize = 9;
    pub const VOWEL_LEFT: usize = 10;
    pub const VOWEL_RIGHT: usize = 11;
    pub const POLARITY: usize = 12;
    pub const RING_AMOUNT: usize = 13;
    pub const OSC1: usize = 14;
    pub const OSC2: usize = 15;
    pub const OSC3: usize = 16;
    pub const FILTER1: usize = 17;
}

pub mod amp {
    pub const FILTER1: usize = 0;
    pub const FILTER2: usize = 1;
    pub const VELOCITY: usize = 2;
    pub const GAIN: usize = 3;
    pub const PAN: usize = 4;
}

pub mod distortion {
    pub const ON: usize = 0;
    pub const ALGORITHM: usize = 1;
    pub const BOOST: usize = 2;
    pub const MIX: usize = 3;
}

pub mod envelope {
    pub const ATTACK: usize = 0;
    pub const DECAY: usize = 1;
    pub const SUSTAIN: usize = 2;
    pub const RELEASE: usize = 3;
    pub const LOOP: usize = 4;
}

pub mod lfo {
    pub const WAVE: usize = 0;
    pub const FREQUENCY: usize = 1;
    pub const RESET: usize = 2;
    pub const SYNC: usize = 3;
    pub const NUMERATOR: usize = 4;
    pub const DENOMINATOR: usize = 5;
}

pub mod delay {
    pub const ON: usize = 0;
    pub const POSITION: usize = 1;
    pub const TIME: usize = 2;
    pub const FEEDBACK: usize = 3;
    pub const HIGHPASS: usize = 4;
    pub const DUCKING: usize = 5;
    pub const DRY: usize = 6;
    pub const WET: usize = 7;
    pub const PING_PONG: usize = 8;
    pub const SYNC: usize = 9;
    pub const NUMERATOR: usize = 10;
    pub const DENOMINATOR: usize = 11;
}

pub mod phaser {
    pub const ON: usize = 0;
    pub const POSITION: usize = 1;
    pub const RESET: usize = 2;
    pub const RATE: usize = 3;
    pub const AMOUNT: usize = 4;
    pub const FREQUENCY: usize = 5;
    pub const FEEDBACK: usize = 6;
    pub const MIX: usize = 7;
    pub const SYNC: usize = 8;
    pub const NUMERATOR: usize = 9;
    pub const DENOMINATOR: usize = 10;
}

pub mod flanger {
    pub const ON: usize = 0;
    pub const POSITION: usize = 1;
    pub const RESET: usize = 2;
    pub const RATE: usize = 3;
    pub const AMOUNT: usize = 4;
    pub const FEEDBACK: usize = 5;
    pub const MIX: usize = 6;
    pub const SYNC: usize = 7;
    pub const NUMERATOR: usize = 8;
    pub const DENOMINATOR: usize = 9;
}

pub mod chorus {
    pub const ON: usize = 0;
    pub const POSITION: usize = 1;
    pub const RESET: usize = 2;
    pub const RATE: usize = 3;
    pub const AMOUNT: usize = 4;
    pub const FEEDBACK: usize = 5;
    pub const MIX: usize = 6;
    pub const SYNC: usize = 7;
    pub const NUMERATOR: usize = 8;
    pub const DENOMINATOR: usize = 9;
}

pub mod reverb {
    pub const ON: usize = 0;
    pub const POSITION: usize = 1;
    pub const DELAY: usize = 2;
    pub const HALL: usize = 3;
    pub const DAMPING: usize = 4;
    pub const EQ_GAIN: usize = 5;
    pub const EQ_FREQUENCY: usize = 6;
    pub const MIX: usize = 7;
}

pub mod play {
    pub const UNISON: usize = 0;
    pub const MODE: usize = 1;
    pub const DETUNE: usize = 2;
    pub const WIDTH: usize = 3;
    pub const GLIDE: usize = 4;
    pub const BEND_RANGE: usize = 5;
    pub const BEND: usize = 6;
    pub const WHEEL: usize = 7;
    pub const X: usize = 8;
    pub const Y: usize = 9;
    pub const MASTER: usize = 10;
}

pub mod arp {
    pub const ON: usize = 0;
    pub const ONE_SHOT: usize = 1;
    pub const OCTAVES: usize = 2;
    pub const DIRECTION: usize = 3;
    pub const STEPS: usize = 4;
    pub const GATE: usize = 5;
    pub const NUMERATOR: usize = 6;
    pub const DENOMINATOR: usize = 7;
    pub const ON1: usize = 8;
    pub const TRANSPOSE1: usize = 9;
    pub const FIRST1: usize = 10;
    pub const SECOND1: usize = 11;
}

pub mod row {
    pub const SOURCE: usize = 0;
    pub const TARGET1: usize = 1;
    pub const TARGET2: usize = 2;
    pub const SCALE: usize = 3;
    pub const AMOUNT1: usize = 4;
    pub const AMOUNT2: usize = 5;
    pub const SCALE_AMOUNT: usize = 6;
}
