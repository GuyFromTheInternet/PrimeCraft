// This file is derived from three files of OpenJDK 25.0.1+8 (tag jdk-25.0.1+8 of openjdk/jdk25u):
// src/hotspot/cpu/x86/stubGenerator_x86_64_sin.cpp, stubGenerator_x86_64_cos.cpp and
// stubGenerator_x86_64_constants.cpp. Like them, it is licensed under the GNU General Public License version 2 only
// (GPL-2.0-only). Their notices follow, unchanged.
//
// From stubGenerator_x86_64_sin.cpp and stubGenerator_x86_64_cos.cpp:
//
// /*
//  * Copyright (c) 2016, 2024, Intel Corporation. All rights reserved.
//  * Intel Math Library (LIBM) Source Code
//  *
//  * DO NOT ALTER OR REMOVE COPYRIGHT NOTICES OR THIS FILE HEADER.
//  *
//  * This code is free software; you can redistribute it and/or modify it
//  * under the terms of the GNU General Public License version 2 only, as
//  * published by the Free Software Foundation.
//  *
//  * This code is distributed in the hope that it will be useful, but WITHOUT
//  * ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or
//  * FITNESS FOR A PARTICULAR PURPOSE.  See the GNU General Public License
//  * version 2 for more details (a copy is included in the LICENSE file that
//  * accompanied this code).
//  *
//  * You should have received a copy of the GNU General Public License version
//  * 2 along with this work; if not, write to the Free Software Foundation,
//  * Inc., 51 Franklin St, Fifth Floor, Boston, MA 02110-1301 USA.
//  *
//  * Please contact Oracle, 500 Oracle Parkway, Redwood Shores, CA 94065 USA
//  * or visit www.oracle.com if you need additional information or have any
//  * questions.
//  *
//  */
//
// From stubGenerator_x86_64_constants.cpp:
//
// /*
//  * Copyright (c) 2022, 2025, Oracle and/or its affiliates. All rights reserved.
//  * DO NOT ALTER OR REMOVE COPYRIGHT NOTICES OR THIS FILE HEADER.
//  *
//  * This code is free software; you can redistribute it and/or modify it
//  * under the terms of the GNU General Public License version 2 only, as
//  * published by the Free Software Foundation.
//  *
//  * This code is distributed in the hope that it will be useful, but WITHOUT
//  * ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or
//  * FITNESS FOR A PARTICULAR PURPOSE.  See the GNU General Public License
//  * version 2 for more details (a copy is included in the LICENSE file that
//  * accompanied this code).
//  *
//  * You should have received a copy of the GNU General Public License version
//  * 2 along with this work; if not, write to the Free Software Foundation,
//  * Inc., 51 Franklin St, Fifth Floor, Boston, MA 02110-1301 USA.
//  *
//  * Please contact Oracle, 500 Oracle Parkway, Redwood Shores, CA 94065 USA
//  * or visit www.oracle.com if you need additional information or have any
//  * questions.
//  *
//  */
//! `Math.sin` and `Math.cos` as HotSpot computes them on x86-64, bit for bit (Java: `java.lang.Math.sin` and
//! `Math.cos`, through HotSpot's `StubRoutines::dsin` and `dcos`).
//!
//! HotSpot does not compute these with fdlibm, as `StrictMath` does. On x86-64 the interpreter, C1 and C2 all call
//! the same two stubs, which come from Intel's maths library (LIBM). This module is a port of those stubs from
//! OpenJDK 25.0.1+8, the JDK the Java PrimeCraft runs on. It gives the JVM's bits for every double, NaN included, on
//! any platform with IEEE doubles. It is GPL-2.0-only, like the stubs: see the notices above.
//!
//! How the port reads next to the assembly:
//! - Floating-point operations keep the stub's order and operands. Rust never fuses or reorders them, and the stubs
//!   use no FMA, so the results are the same.
//! - A packed SSE operation becomes one scalar operation for each lane that is read later. Unread lanes are left out.
//! - Integer instructions work on the bits. A 32-bit instruction (`movl`, `addl`, `shrl`) works on `u32`, because
//!   x86-64 zero-extends its result; a 64-bit one on `u64`. Variable shifts wrap their count as x86 does.
//! - Comments name the stub's labels and instructions where that helps.
//!
//! The paths, by |x|:
//! - below 2^-252: sin gives x back, and cos gives 1 - |x|;
//! - from 2^-252 to 90112: x = N·π/32 + r, a table of sin and cos at the 64 multiples of π/32, and polynomials in r;
//! - from 90112 to `f64::MAX`: a Payne-Hanek reduction against the bits of 2/π, then the same polynomials;
//! - infinities and NaN: `x * -0.0`, which is NaN.
//!
//! sin and cos do the same arithmetic on every finite path. cos only enters the table 16 entries (π/2) further on.

/// 32/π (`PI32INV`).
const PI32INV: f64 = f64::from_bits(0x4024_5F30_6DC9_C883);
/// 0.5 (`ONEHALF`), given x's sign to round N half away from zero.
const ONEHALF: u64 = 0x3FE0_0000_0000_0000;
/// `SIGN_MASK`.
const SIGN_MASK: u64 = 0x8000_0000_0000_0000;
/// π/32 in three parts (`P_1`, `P_2`, `P_3`). The first two have 32 significant bits, so N times them is exact.
const P_1: f64 = f64::from_bits(0x3FB9_21FB_5440_0000);
const P_2: f64 = f64::from_bits(0x3D90_B461_1A60_0000);
const P_3: f64 = f64::from_bits(0x3B63_198A_2E03_7073);
/// The polynomial coefficients, as two lanes: `[0]` for (sin r - r) / r³, `[1]` for (cos r - 1) / r².
const SC_1: [f64; 2] = [f64::from_bits(0xBFC5_5555_5555_5555), f64::from_bits(0xBFE0_0000_0000_0000)];
const SC_2: [f64; 2] = [f64::from_bits(0x3F81_1111_1111_1111), f64::from_bits(0x3FA5_5555_5555_5555)];
const SC_3: [f64; 2] = [f64::from_bits(0xBF2A_01A0_1A01_A01A), f64::from_bits(0xBF56_C16C_16C1_6C17)];
const SC_4: [f64; 2] = [f64::from_bits(0x3EC7_1DE3_A556_C734), f64::from_bits(0x3EFA_01A0_1A01_A01A)];
/// π/4 as a high and a low part (`PI_4`).
const PI_4: [f64; 2] = [f64::from_bits(0x3FE9_21FB_4000_0000), f64::from_bits(0x3E64_442D_1846_9899)];
/// 1 - 2^-53 (`ALL_ONES`, in the sin stub).
const ALL_ONES: f64 = f64::from_bits(0x3FEF_FFFF_FFFF_FFFF);
/// `ONE`.
const ONE: f64 = f64::from_bits(0x3FF0_0000_0000_0000);

/// The bits of 2/π, 32 to a word, after two words of zeros (`PI_INV_TABLE`).
#[rustfmt::skip]
const PI_INV_TABLE: [u32; 41] = [
    0x0000_0000, 0x0000_0000, 0xA2F9_836E, 0x4E44_1529, 0xFC27_57D1, 0xF534_DDC0, 0xDB62_9599, 0x3C43_9041,
    0xFE51_63AB, 0xDEBB_C561, 0xB724_6E3A, 0x424D_D2E0, 0x0649_2EEA, 0x09D1_921C, 0xFE1D_EB1C, 0xB129_A73E,
    0xE882_35F5, 0x2EBB_4484, 0xE99C_7026, 0xB45F_7E41, 0x3991_D639, 0x8353_39F4, 0x9C84_5F8B, 0xBDF9_283B,
    0x1FF8_97FF, 0xDE05_980F, 0xEF2F_118B, 0x5A0A_6D1F, 0x6D36_7ECF, 0x27CB_09B7, 0x4F46_3F66, 0x9E5F_EA2D,
    0x7527_BAC7, 0xEBE5_F17B, 0x3D07_39F7, 0x8A52_92EA, 0x6BFB_5FB1, 0x1F8D_5D08, 0x5603_3046, 0xFC7B_6BAB,
    0xF0CF_BC21,
];

/// One entry for each B = M·π/32, M = 0..63 (`Ctable`): `[C_hl, S_hi, S_lo, sigma]`, where sigma is the power of two
/// closest to cos B, C_hl is cos B - sigma, and S_hi + S_lo is sin B.
const CTABLE: [[u64; 4]; 64] = [
    [0x0000_0000_0000_0000, 0x0000_0000_0000_0000, 0x0000_0000_0000_0000, 0x3FF0_0000_0000_0000],
    [0xBF73_B92E_176D_6D31, 0x3FB9_17A6_BC29_B42C, 0xBC3E_2718_E000_0000, 0x3FF0_0000_0000_0000],
    [0xBF93_AD06_0114_69FB, 0x3FC8_F8B8_3C69_A60B, 0xBC62_6D19_C000_0000, 0x3FF0_0000_0000_0000],
    [0xBFA6_0BEA_939D_225A, 0x3FD2_9406_2ED5_9F06, 0xBC75_D28D_A000_0000, 0x3FF0_0000_0000_0000],
    [0xBFB3_7CA1_866B_95CF, 0x3FD8_7DE2_A6AE_A963, 0xBC67_2CED_E000_0000, 0x3FF0_0000_0000_0000],
    [0xBFBE_3A68_73FA_1279, 0x3FDE_2B5D_3806_F63B, 0x3C5E_0D89_2000_0000, 0x3FF0_0000_0000_0000],
    [0xBFC5_9267_5BC5_7974, 0x3FE1_C73B_39AE_68C8, 0x3C8B_25DD_2000_0000, 0x3FF0_0000_0000_0000],
    [0xBFCD_0DFE_53AB_A2FD, 0x3FE4_4CF3_2509_1DD6, 0x3C68_076A_2000_0000, 0x3FF0_0000_0000_0000],
    [0x3FCA_8279_99FC_EF32, 0x3FE6_A09E_667F_3BCD, 0xBC8B_DD34_2000_0000, 0x3FE0_0000_0000_0000],
    [0x3FC1_33CC_9424_7758, 0x3FE8_BC80_6B15_1741, 0xBC82_C5E1_2000_0000, 0x3FE0_0000_0000_0000],
    [0x3FAC_73B3_9AE6_8C87, 0x3FEA_9B66_290E_A1A3, 0x3C39_F630_E000_0000, 0x3FE0_0000_0000_0000],
    [0xBF9D_4A2C_7F90_9C4E, 0x3FEC_38B2_F180_BDB1, 0xBC76_E0B1_8000_0000, 0x3FE0_0000_0000_0000],
    [0xBFBE_0875_6545_5A75, 0x3FED_906B_CF32_8D46, 0x3C74_57E6_2000_0000, 0x3FE0_0000_0000_0000],
    [0x3FA4_A031_76AC_F82D, 0x3FEE_9F41_56C6_2DDA, 0x3C87_60B1_E000_0000, 0x3FD0_0000_0000_0000],
    [0xBFAC_1D1F_0E59_67D5, 0x3FEF_6297_CFF7_5CB0, 0x3C75_6217_2000_0000, 0x3FD0_0000_0000_0000],
    [0xBF9B_A165_0F59_2F50, 0x3FEF_D88D_A3D1_2526, 0xBC88_7DF6_4000_0000, 0x3FC0_0000_0000_0000],
    [0x0000_0000_0000_0000, 0x3FF0_0000_0000_0000, 0x0000_0000_0000_0000, 0x0000_0000_0000_0000],
    [0x3F9B_A165_0F59_2F50, 0x3FEF_D88D_A3D1_2526, 0xBC88_7DF6_4000_0000, 0xBFC0_0000_0000_0000],
    [0x3FAC_1D1F_0E59_67D5, 0x3FEF_6297_CFF7_5CB0, 0x3C75_6217_2000_0000, 0xBFD0_0000_0000_0000],
    [0xBFA4_A031_76AC_F82D, 0x3FEE_9F41_56C6_2DDA, 0x3C87_60B1_E000_0000, 0xBFD0_0000_0000_0000],
    [0x3FBE_0875_6545_5A75, 0x3FED_906B_CF32_8D46, 0x3C74_57E6_2000_0000, 0xBFE0_0000_0000_0000],
    [0x3F9D_4A2C_7F90_9C4E, 0x3FEC_38B2_F180_BDB1, 0xBC76_E0B1_8000_0000, 0xBFE0_0000_0000_0000],
    [0xBFAC_73B3_9AE6_8C87, 0x3FEA_9B66_290E_A1A3, 0x3C39_F630_E000_0000, 0xBFE0_0000_0000_0000],
    [0xBFC1_33CC_9424_7758, 0x3FE8_BC80_6B15_1741, 0xBC82_C5E1_2000_0000, 0xBFE0_0000_0000_0000],
    [0xBFCA_8279_99FC_EF32, 0x3FE6_A09E_667F_3BCD, 0xBC8B_DD34_2000_0000, 0xBFE0_0000_0000_0000],
    [0x3FCD_0DFE_53AB_A2FD, 0x3FE4_4CF3_2509_1DD6, 0x3C68_076A_2000_0000, 0xBFF0_0000_0000_0000],
    [0x3FC5_9267_5BC5_7974, 0x3FE1_C73B_39AE_68C8, 0x3C8B_25DD_2000_0000, 0xBFF0_0000_0000_0000],
    [0x3FBE_3A68_73FA_1279, 0x3FDE_2B5D_3806_F63B, 0x3C5E_0D89_2000_0000, 0xBFF0_0000_0000_0000],
    [0x3FB3_7CA1_866B_95CF, 0x3FD8_7DE2_A6AE_A963, 0xBC67_2CED_E000_0000, 0xBFF0_0000_0000_0000],
    [0x3FA6_0BEA_939D_225A, 0x3FD2_9406_2ED5_9F06, 0xBC75_D28D_A000_0000, 0xBFF0_0000_0000_0000],
    [0x3F93_AD06_0114_69FB, 0x3FC8_F8B8_3C69_A60B, 0xBC62_6D19_C000_0000, 0xBFF0_0000_0000_0000],
    [0x3F73_B92E_176D_6D31, 0x3FB9_17A6_BC29_B42C, 0xBC3E_2718_E000_0000, 0xBFF0_0000_0000_0000],
    [0x0000_0000_0000_0000, 0x0000_0000_0000_0000, 0x0000_0000_0000_0000, 0xBFF0_0000_0000_0000],
    [0x3F73_B92E_176D_6D31, 0xBFB9_17A6_BC29_B42C, 0x3C3E_2718_E000_0000, 0xBFF0_0000_0000_0000],
    [0x3F93_AD06_0114_69FB, 0xBFC8_F8B8_3C69_A60B, 0x3C62_6D19_C000_0000, 0xBFF0_0000_0000_0000],
    [0x3FA6_0BEA_939D_225A, 0xBFD2_9406_2ED5_9F06, 0x3C75_D28D_A000_0000, 0xBFF0_0000_0000_0000],
    [0x3FB3_7CA1_866B_95CF, 0xBFD8_7DE2_A6AE_A963, 0x3C67_2CED_E000_0000, 0xBFF0_0000_0000_0000],
    [0x3FBE_3A68_73FA_1279, 0xBFDE_2B5D_3806_F63B, 0xBC5E_0D89_2000_0000, 0xBFF0_0000_0000_0000],
    [0x3FC5_9267_5BC5_7974, 0xBFE1_C73B_39AE_68C8, 0xBC8B_25DD_2000_0000, 0xBFF0_0000_0000_0000],
    [0x3FCD_0DFE_53AB_A2FD, 0xBFE4_4CF3_2509_1DD6, 0xBC68_076A_2000_0000, 0xBFF0_0000_0000_0000],
    [0xBFCA_8279_99FC_EF32, 0xBFE6_A09E_667F_3BCD, 0x3C8B_DD34_2000_0000, 0xBFE0_0000_0000_0000],
    [0xBFC1_33CC_9424_7758, 0xBFE8_BC80_6B15_1741, 0x3C82_C5E1_2000_0000, 0xBFE0_0000_0000_0000],
    [0xBFAC_73B3_9AE6_8C87, 0xBFEA_9B66_290E_A1A3, 0xBC39_F630_E000_0000, 0xBFE0_0000_0000_0000],
    [0x3F9D_4A2C_7F90_9C4E, 0xBFEC_38B2_F180_BDB1, 0x3C76_E0B1_8000_0000, 0xBFE0_0000_0000_0000],
    [0x3FBE_0875_6545_5A75, 0xBFED_906B_CF32_8D46, 0xBC74_57E6_2000_0000, 0xBFE0_0000_0000_0000],
    [0xBFA4_A031_76AC_F82D, 0xBFEE_9F41_56C6_2DDA, 0xBC87_60B1_E000_0000, 0xBFD0_0000_0000_0000],
    [0x3FAC_1D1F_0E59_67D5, 0xBFEF_6297_CFF7_5CB0, 0xBC75_6217_2000_0000, 0xBFD0_0000_0000_0000],
    [0x3F9B_A165_0F59_2F50, 0xBFEF_D88D_A3D1_2526, 0x3C88_7DF6_4000_0000, 0xBFC0_0000_0000_0000],
    [0x0000_0000_0000_0000, 0xBFF0_0000_0000_0000, 0x0000_0000_0000_0000, 0x0000_0000_0000_0000],
    [0xBF9B_A165_0F59_2F50, 0xBFEF_D88D_A3D1_2526, 0x3C88_7DF6_4000_0000, 0x3FC0_0000_0000_0000],
    [0xBFAC_1D1F_0E59_67D5, 0xBFEF_6297_CFF7_5CB0, 0xBC75_6217_2000_0000, 0x3FD0_0000_0000_0000],
    [0x3FA4_A031_76AC_F82D, 0xBFEE_9F41_56C6_2DDA, 0xBC87_60B1_E000_0000, 0x3FD0_0000_0000_0000],
    [0xBFBE_0875_6545_5A75, 0xBFED_906B_CF32_8D46, 0xBC74_57E6_2000_0000, 0x3FE0_0000_0000_0000],
    [0xBF9D_4A2C_7F90_9C4E, 0xBFEC_38B2_F180_BDB1, 0x3C76_E0B1_8000_0000, 0x3FE0_0000_0000_0000],
    [0x3FAC_73B3_9AE6_8C87, 0xBFEA_9B66_290E_A1A3, 0xBC39_F630_E000_0000, 0x3FE0_0000_0000_0000],
    [0x3FC1_33CC_9424_7758, 0xBFE8_BC80_6B15_1741, 0x3C82_C5E1_2000_0000, 0x3FE0_0000_0000_0000],
    [0x3FCA_8279_99FC_EF32, 0xBFE6_A09E_667F_3BCD, 0x3C8B_DD34_2000_0000, 0x3FE0_0000_0000_0000],
    [0xBFCD_0DFE_53AB_A2FD, 0xBFE4_4CF3_2509_1DD6, 0xBC68_076A_2000_0000, 0x3FF0_0000_0000_0000],
    [0xBFC5_9267_5BC5_7974, 0xBFE1_C73B_39AE_68C8, 0xBC8B_25DD_2000_0000, 0x3FF0_0000_0000_0000],
    [0xBFBE_3A68_73FA_1279, 0xBFDE_2B5D_3806_F63B, 0xBC5E_0D89_2000_0000, 0x3FF0_0000_0000_0000],
    [0xBFB3_7CA1_866B_95CF, 0xBFD8_7DE2_A6AE_A963, 0x3C67_2CED_E000_0000, 0x3FF0_0000_0000_0000],
    [0xBFA6_0BEA_939D_225A, 0xBFD2_9406_2ED5_9F06, 0x3C75_D28D_A000_0000, 0x3FF0_0000_0000_0000],
    [0xBF93_AD06_0114_69FB, 0xBFC8_F8B8_3C69_A60B, 0x3C62_6D19_C000_0000, 0x3FF0_0000_0000_0000],
    [0xBF73_B92E_176D_6D31, 0xBFB9_17A6_BC29_B42C, 0x3C3E_2718_E000_0000, 0x3FF0_0000_0000_0000],
];

/// `Math.sin(x)`, bit for bit as HotSpot computes it on x86-64 (JDK 25.0.1): Intel's LIBM stub, not fdlibm.
#[inline]
pub fn sin(x: f64) -> f64 {
    // movl(rax, [x's high word]); andl(rax, 0x7FFF0000); subl(rax, 0x30300000); cmpl(rax, 0x10C50000)
    let rax = (high_word(x) & 0x7FFF_0000).wrapping_sub(0x3030_0000);
    if rax <= 0x10C5_0000 {
        // jcc(above) not taken: 2^-252 <= |x| < 90112. The table entry is N mod 64 (andl(rdx, 63)).
        let n = round_32_over_pi(x) as i32; // cvttsd2sil
        return evaluate(x, None, n as f64, n as u32 & 63);
    }
    // L_2TAG_PACKET_0_0_1: the same comparison, signed.
    if rax as i32 <= 0x10C5_0000 {
        // |x| < 2^-252. shrl(rax, 20); cmpl(rax, 3325) picks out an exponent field of 0: zeros and subnormals.
        if rax >> 20 == 3325 {
            return x * ALL_ONES;
        }
        // L_2TAG_PACKET_2_0_1 computes 2^-55 * (2^55 * x - x) into xmm3, which is never read: x comes back as it is.
        return x;
    }
    // L_2TAG_PACKET_1_0_1
    if is_inf_or_nan(x) {
        return inf_or_nan(x); // L_2TAG_PACKET_3_0_1
    }
    let (y, y_lo, octant) = reduce_huge(x);
    // L_2TAG_PACKET_12_0_1: as the main path, on the reduced argument, with its octant added to the table index.
    let n = round_32_over_pi(y) as i32; // cvttsd2sil
    evaluate(y, Some(y_lo), n as f64, (n as u32).wrapping_add(1_865_216).wrapping_add(octant << 3) & 63)
}

/// `Math.cos(x)`, bit for bit as HotSpot computes it on x86-64 (JDK 25.0.1): Intel's LIBM stub, not fdlibm.
#[inline]
pub fn cos(x: f64) -> f64 {
    // B1_2: the same test as sin's.
    let rax = (high_word(x) & 0x7FFF_0000).wrapping_sub(0x3030_0000);
    if rax <= 0x10C5_0000 {
        // 2^-252 <= |x| < 90112. addq(rdx, 1865232); andq(rdx, 63): N + 16 mod 64, as cos B = sin(B + π/2).
        let n = round_32_over_pi(x) as i32; // cvttsd2sil
        return evaluate(x, None, n as f64, (n as u32).wrapping_add(1_865_232) & 63);
    }
    // L_2TAG_PACKET_0_0_1
    if rax as i32 <= 0x10C5_0000 {
        // |x| < 2^-252: pextrw, andl(rax, 32767) and pinsrw clear the sign; then ONE - |x|.
        return ONE - f64::from_bits(x.to_bits() & !SIGN_MASK);
    }
    // L_2TAG_PACKET_1_0_1
    if is_inf_or_nan(x) {
        return inf_or_nan(x); // L_2TAG_PACKET_2_0_1
    }
    let (y, y_lo, octant) = reduce_huge(x);
    // L_2TAG_PACKET_11_0_1. Unlike sin, cos converts N with 64-bit instructions here (cvttsd2siq, cvtsi2sdq); |N| is at
    // most 9 by now, so the two agree, but the port keeps the stub's width.
    let n = round_32_over_pi(y) as i64;
    evaluate(y, Some(y_lo), n as f64, (n as u32).wrapping_add(1_865_232).wrapping_add(octant << 3) & 63)
}

/// The high 32 bits of `x` (`movl(rax, Address(rsp, 12))`).
#[inline(always)]
fn high_word(x: f64) -> u32 {
    (x.to_bits() >> 32) as u32
}

/// x·32/π plus 0.5 with x's sign, so truncating it rounds N half away from zero: `mulsd(xmm1 = PI32INV, xmm0)`,
/// `pand(xmm4 = SIGN_MASK, xmm0)`, `por(xmm5 = ONEHALF, xmm4)`, `addpd(xmm1, xmm5)`.
///
/// The callers truncate with `as`, which saturates where `cvttsd2si` gives `0x80000000`. Neither can happen here:
/// |x| < 90112 makes this less than 2^20.
#[inline(always)]
fn round_32_over_pi(x: f64) -> f64 {
    PI32INV * x + f64::from_bits(ONEHALF | (x.to_bits() & SIGN_MASK))
}

/// `pextrw(rax, xmm0, 3); andl(rax, 32752); cmpl(rax, 32752)`: the exponent field is all ones.
#[inline(always)]
fn is_inf_or_nan(x: f64) -> bool {
    (x.to_bits() >> 48) as u32 & 32752 == 32752
}

/// `mulsd(xmm0, NEG_ZERO)`: x · -0.0 for an infinity or a NaN, with the bits x86 gives. A NaN comes back quiet, with
/// its sign and payload; an infinity gives x86's default NaN. The bits are written out because Rust does not promise
/// which NaN an operation returns, and other platforms differ.
#[cold]
fn inf_or_nan(x: f64) -> f64 {
    if x.is_nan() { f64::from_bits(x.to_bits() | 0x0008_0000_0000_0000) } else { f64::from_bits(0xFFF8_0000_0000_0000) }
}

/// The main path, which both stubs share: x = N·π/32 + r + c, then sin(B + r + c) from the table entry for B and
/// polynomials in r. `nd` is N as a double, and `index` the table entry. `x_lo` is the low part of a huge argument's
/// reduction (xmm6), which the paths after L_2TAG_PACKET_12_0_1 (sin) and _11_0_1 (cos) subtract from -c.
///
/// The statements follow the sin stub's order. The cos stub orders some independent operations differently and adds
/// the final sum in the other order; every operand pair is the same, and IEEE addition and multiplication are
/// commutative, so the bits are too.
#[inline(always)]
fn evaluate(x: f64, x_lo: Option<f64>, nd: f64, index: u32) -> f64 {
    let entry = &CTABLE[index as usize];
    let c_hl = f64::from_bits(entry[0]);
    let s_hi = f64::from_bits(entry[1]);
    let s_lo = f64::from_bits(entry[2]);
    let sigma = f64::from_bits(entry[3]);

    let m1 = P_1 * nd; // mulsd(xmm3, xmm1)
    let m2 = P_2 * nd; // mulpd(xmm6, xmm1): both lanes
    let m3 = nd * P_3; // mulsd(xmm1, P_3)
    let r1 = x - m1; // subsd(xmm4, xmm3), and the same into xmm0
    let r = r1 - m2; // subsd(xmm4, xmm6), and subpd(xmm0, xmm6) into both lanes
    let mut p4 = [SC_4[0] * r1, SC_4[1] * r1]; // mulpd(xmm5, xmm0)
    let s_hi_r = s_hi * r; // mulsd(xmm7, xmm4)
    let c1 = r1 - r; // subsd(xmm3, xmm4)
    p4 = [p4[0] * r, p4[1] * r]; // mulpd(xmm5, xmm0)
    let r2 = r * r; // mulpd(xmm0, xmm0)
    let c2 = c1 - m2; // subsd(xmm3, xmm6)
    let mut neg_c = m3 - c2; // subsd(xmm1, xmm3)
    let c_hl_sigma = c_hl + sigma; // addsd(xmm2, xmm3)
    let neg_d = s_hi_r - c_hl_sigma; // subsd(xmm7, xmm2)
    if let Some(x_lo) = x_lo {
        neg_c -= x_lo; // subsd(xmm1, xmm6)
    }
    let scale_sin = c_hl_sigma * r; // mulsd(xmm2, xmm4)
    let mut p2 = [SC_2[0] * r2, SC_2[1] * r2]; // mulpd(xmm6, xmm0)
    let rs = sigma * r; // mulsd(xmm3, xmm4)
    let scale = [scale_sin * r2, s_hi * r2]; // mulpd(xmm2, xmm0)
    let r4 = r2 * r2; // mulpd(xmm0, xmm0)
    p4 = [p4[0] + SC_3[0], p4[1] + SC_3[1]]; // addpd(xmm5, SC_3)
    let med = r * c_hl; // mulsd(xmm4, [rax])
    p2 = [p2[0] + SC_1[0], p2[1] + SC_1[1]]; // addpd(xmm6, SC_1)
    p4 = [p4[0] * r4, p4[1] * r4]; // mulpd(xmm5, xmm0)
    let res_int = rs + s_hi; // addsd(xmm3, [rax + 8])
    let mut corr = neg_c * neg_d; // mulpd(xmm1, xmm7)
    let res_hi = med + res_int; // addsd(xmm4, xmm3)
    let poly = [p2[0] + p4[0], p2[1] + p4[1]]; // addpd(xmm6, xmm5)
    let k0 = s_hi - res_int; // subsd(xmm5, xmm3)
    let k1 = res_int - res_hi; // subsd(xmm3, xmm4)
    corr += s_lo; // addsd(xmm1, [rax + 16])
    let pols = [poly[0] * scale[0], poly[1] * scale[1]]; // mulpd(xmm6, xmm2)
    let k2 = k0 + rs; // addsd(xmm5, xmm0)
    let k3 = k1 + med; // addsd(xmm3, xmm7)
    let mut res_lo = corr + k2; // addsd(xmm1, xmm5)
    res_lo += k3; // addsd(xmm1, xmm3)
    res_lo += pols[0]; // addsd(xmm1, xmm6)
    res_lo += pols[1]; // unpckhpd(xmm6, xmm6); addsd(xmm1, xmm6)
    res_hi + res_lo // addsd(xmm0, xmm1)
}

/// Payne-Hanek reduction for 90112 <= |x| < ∞, from L_2TAG_PACKET_1_0_1 to L_2TAG_PACKET_11_0_1 (sin; cos's labels
/// are numbered one lower after _2_). The two stubs' code here is the same.
///
/// The 53-bit significand times a window of 2/π's bits gives a fixed-point fraction in r9:r10:r8, with the octant
/// above it. A fraction of one half or more is replaced by its complement, and the sign flipped. The result is the
/// reduced argument as a high and a low part (xmm0 and xmm6), and the octant (eax).
#[cold]
#[inline(never)]
fn reduce_huge(x: f64) -> (f64, f64, u32) {
    const M32: u64 = 0xFFFF_FFFF;
    let bits = x.to_bits();
    let word3 = (bits >> 48) as u32; // pextrw(_, xmm0, 3)

    // rcx: the byte offset into PI_INV_TABLE of the window for this exponent.
    let offset = ((word3 & 32752).wrapping_sub(16224) >> 7) & 65532;
    let table = |k: u32| PI_INV_TABLE[(offset / 4 + k) as usize] as u64; // movl(_, Address(rcx, 4k))

    // The significand: its low word in rdx, its high 21 bits with the hidden bit in rax.
    let mut rax = bits; // movdq(rax, xmm0)
    let mut r10 = table(5);
    let mut r8 = table(6);
    let mut rdx = rax & M32; // movl(rdx, rax)
    rax >>= 21; // shrq(rax, 21)
    rax = ((rax as u32 | 0x8000_0000) >> 11) as u64; // orl(rax, INT_MIN); shrl(rax, 11)

    // Multiply the window by the significand, a 32-bit word at a time, carrying in 64-bit registers.
    let mut r9 = r10 & M32; // movl(r9, r10)
    r10 = r10.wrapping_mul(rdx); // imulq(r10, rdx)
    r9 = r9.wrapping_mul(rax);
    r8 = r8.wrapping_mul(rax);
    let mut rsi = table(4);
    let mut rdi = table(3);
    let mut r11 = r10 & M32;
    r10 >>= 32;
    r9 = r9.wrapping_add(r10);
    r11 = r11.wrapping_add(r8);
    r8 = r11 & M32;
    r11 >>= 32;
    r9 = r9.wrapping_add(r11);
    r10 = rsi & M32;
    rsi = rsi.wrapping_mul(rdx);
    r10 = r10.wrapping_mul(rax);
    r11 = rdi & M32;
    rdi = rdi.wrapping_mul(rdx);
    let mut rbx = rsi & M32;
    rsi >>= 32;
    r9 = r9.wrapping_add(rbx);
    rbx = r9 & M32;
    r9 >>= 32;
    r10 = r10.wrapping_add(rsi);
    r10 = r10.wrapping_add(r9);
    rbx <<= 32;
    r8 |= rbx;
    r11 = r11.wrapping_mul(rax);
    r9 = table(2);
    rsi = table(1);
    rbx = rdi & M32;
    rdi >>= 32;
    r10 = r10.wrapping_add(rbx);
    rbx = r10 & M32;
    r10 >>= 32;
    r11 = r11.wrapping_add(rdi);
    r11 = r11.wrapping_add(r10);
    rdi = r9; // movq(rdi, r9)
    r9 = r9.wrapping_mul(rdx);
    rdi = rdi.wrapping_mul(rax);
    r10 = r9 & M32;
    r9 >>= 32;
    r11 = r11.wrapping_add(r10);
    r10 = r11 & M32;
    r11 >>= 32;
    rdi = rdi.wrapping_add(r9);
    rdi = rdi.wrapping_add(r11);
    r9 = rsi; // movq(r9, rsi)
    rsi = rsi.wrapping_mul(rdx);
    r9 = r9.wrapping_mul(rax);
    r10 <<= 32;
    r10 |= rbx;
    rax = table(0);
    r11 = rsi & M32;
    rsi >>= 32;
    rdi = rdi.wrapping_add(r11);
    r11 = rdi & M32;
    rdi >>= 32;
    r9 = r9.wrapping_add(rsi);
    r9 = r9.wrapping_add(rdi);
    rdx = rdx.wrapping_mul(rax); // imulq(rdx, rax)

    // ecx: where the binary point falls. subq(rcx, PI_INV_TABLE), three addl(rcx, rcx), addl(rcx, 19), less the
    // unbiased exponent.
    let sign = 32768 & word3; // movl(rsi, 32768); andl(rsi, rbx)
    let exponent = ((word3 >> 4) & 2047).wrapping_sub(1023); // shrl(rbx, 4); andl(rbx, 2047); subl(rbx, 1023)
    let ecx = offset.wrapping_mul(8).wrapping_add(19).wrapping_sub(exponent);
    r9 = r9.wrapping_add(rdx); // addq(r9, rdx)
    let mut edx = ecx.wrapping_add(32); // movl(rdx, rcx); addl(rdx, 32)

    // Split off the octant into rdi, and take the complement of a fraction of one half or more (rbx = 32768 then).
    if ecx as i32 >= 1 {
        let cl = 29u32.wrapping_sub(ecx); // negl(rcx); addl(rcx, 29)
        r9 = (r9 as u32).wrapping_shl(cl) as u64; // shll(r9)
        rdi = r9; // movl(rdi, r9)
        r9 &= 0x1FFF_FFFF; // andl(r9, 536870911)
        if r9 & 0x1000_0000 != 0 {
            // L_2TAG_PACKET_5_0_1 (cos: _4_)
            r9 = (r9 as u32).wrapping_shr(cl) as u64; // shrl(r9)
            rbx = 0x2000_0000u32.wrapping_shr(cl) as u64; // movl(rbx, 536870912); shrl(rbx)
            r9 = (r9 << 32) | r11;
            rbx <<= 32;
            rdi = (rdi as u32).wrapping_add(0x2000_0000) as u64; // addl(rdi, 536870912)
            (r9, r10, r8) = complement(rbx, r9, r10, r8);
            rbx = 32768;
        } else {
            r9 = (r9 as u32).wrapping_shr(cl) as u64; // shrl(r9)
            rbx = 0;
            r9 = (r9 << 32) | r11;
        }
    } else {
        // L_2TAG_PACKET_4_0_1 (cos: _3_)
        let cl = ecx.wrapping_neg(); // negl(rcx)
        r9 = (r9 << 32) | r11;
        r9 = r9.wrapping_shl(cl); // shlq(r9)
        rdi = r9; // movq(rdi, r9)
        if r9 & 0x8000_0000 != 0 {
            // testl(r9, INT_MIN). L_2TAG_PACKET_13_0_1 (cos: _12_)
            r9 = (r9 as u32).wrapping_shr(cl) as u64; // shrl(r9)
            rbx = 0x1_0000_0000u64.wrapping_shr(cl); // mov64(rbx, 0x100000000); shrq(rbx)
            (r9, r10, r8) = complement(rbx, r9, r10, r8);
            rbx = 32768;
            rdi >>= 3; // shrq(rdi, 3)
            rdi = (rdi as u32).wrapping_add(0x2000_0000) as u64; // addl(rdi, 536870912)
        } else {
            r9 = (r9 as u32).wrapping_shr(cl) as u64; // shrl(r9)
            rbx = 0;
            rdi >>= 3; // shrq(rdi, 3)
        }
    }

    // L_2TAG_PACKET_6_0_1, _7_0_1 (cos: _5_, _6_): skip whole words of zeros.
    if r9 == 0 {
        // L_2TAG_PACKET_8_0_1 (cos: _7_)
        edx = edx.wrapping_add(64);
        r9 = r10;
        r10 = r8;
        r8 = 0;
        if r9 == 0 {
            edx = edx.wrapping_add(64);
            r9 = r10;
            r10 = r8;
            if r9 == 0 {
                // xorpd(xmm0, xmm0); xorpd(xmm6, xmm6); jmp(L_2TAG_PACKET_12_0_1). eax still holds the window's
                // first word. No double gets here: none is that close to a multiple of π/4.
                return (0.0, 0.0, rax as u32);
            }
        }
    }

    // L_2TAG_PACKET_9_0_1 (cos: _8_): normalise so that r9's top set bit is bit 29.
    let top = 63 - r9.leading_zeros(); // bsrq(r11, r9)
    let shift = 29 - top as i32; // movl(rcx, 29); subl(rcx, r11)
    if shift > 0 {
        let cl = shift as u32;
        r9 = r9.wrapping_shl(cl); // shlq(r9)
        rax = r10;
        r10 = r10.wrapping_shl(cl); // shlq(r10)
        edx = edx.wrapping_add(cl); // addl(rdx, rcx)
        let cl = 64 - cl; // negl(rcx); addl(rcx, 64)
        rax = rax.wrapping_shr(cl);
        r8 = r8.wrapping_shr(cl);
        r9 |= rax;
        r10 |= r8;
    } else if shift < 0 {
        // L_2TAG_PACKET_10_0_1 (cos: _9_)
        let cl = shift.unsigned_abs(); // negl(rcx)
        r10 = r10.wrapping_shr(cl); // shrq(r10)
        rax = r9;
        r9 = r9.wrapping_shr(cl); // shrq(r9)
        edx = edx.wrapping_sub(cl); // subl(rdx, rcx)
        let cl = 64 - cl; // negl(rcx); addl(rcx, 64)
        rax = rax.wrapping_shl(cl); // shlq(rax)
        r10 |= rax;
    }

    // L_2TAG_PACKET_11_0_1 (cos: _10_): the fraction to doubles, scaled by powers of two built in their top words,
    // then times π/4 as a high and a low part.
    let mut xmm0 = r9 as i64 as f64; // cvtsi2sdq(xmm0, r9)
    r10 >>= 1;
    let mut xmm3 = r10 as i64 as f64; // cvtsi2sdq(xmm3, r10)
    edx <<= 4; // shll(rdx, 4)
    edx = edx.wrapping_neg(); // negl(rdx)
    edx = edx.wrapping_add(16368); // addl(rdx, 16368)
    edx |= sign; // orl(rdx, rsi)
    edx ^= rbx as u32; // xorl(rdx, rbx)
    let xmm4 = f64::from_bits(((edx & 0xFFFF) as u64) << 48); // xorpd(xmm4, xmm4); pinsrw(xmm4, rdx, 3)
    edx = edx.wrapping_sub(1008); // subl(rdx, 1008)
    let xmm5 = f64::from_bits(((edx & 0xFFFF) as u64) << 48); // xorpd(xmm5, xmm5); pinsrw(xmm5, rdx, 3)
    xmm0 *= xmm4; // mulsd(xmm0, xmm4)
    let sign_mask = ((sign << 16) as i32 >> 31) as u32; // shll(rsi, 16); sarl(rsi, 31)
    xmm3 *= xmm5; // mulsd(xmm3, xmm5)
    let mut xmm1 = xmm0; // movdqu(xmm1, xmm0)
    xmm0 *= PI_4[0]; // mulsd(xmm0, xmm2)
    let mut edi = rdi as u32 >> 29; // shrl(rdi, 29)
    xmm1 += xmm3; // addsd(xmm1, xmm3)
    xmm3 *= PI_4[0]; // mulsd(xmm3, xmm2)
    edi = edi.wrapping_add(sign_mask) ^ sign_mask; // addl(rdi, rsi); xorl(rdi, rsi)
    let mut xmm6 = PI_4[1] * xmm1; // mulsd(xmm6, xmm1)
    xmm6 += xmm3; // addsd(xmm6, xmm3)
    let mut xmm2 = xmm0; // movdqu(xmm2, xmm0)
    xmm0 += xmm6; // addsd(xmm0, xmm6)
    xmm2 -= xmm0; // subsd(xmm2, xmm0)
    xmm6 += xmm2; // addsd(xmm6, xmm2)
    (xmm0, xmm6, edi) // movl(rax, rdi)
}

/// `movl(rcx, 0); movl(r11, 0); subq(rcx, r8); sbbq(r11, r10); sbbq(rbx, r9)`, then the results back into r9, r10
/// and r8: the 192-bit difference rbx:0:0 - r9:r10:r8.
#[inline(always)]
fn complement(rbx: u64, r9: u64, r10: u64, r8: u64) -> (u64, u64, u64) {
    let (lo, borrow) = 0u64.overflowing_sub(r8);
    let (mid, borrow) = sub_with_borrow(0, r10, borrow);
    let (hi, _) = sub_with_borrow(rbx, r9, borrow);
    (hi, mid, lo)
}

/// `sbbq`: a - b - borrow, and whether it borrowed.
#[inline(always)]
fn sub_with_borrow(a: u64, b: u64, borrow: bool) -> (u64, bool) {
    let (d, b1) = a.overflowing_sub(b);
    let (d, b2) = d.overflowing_sub(borrow as u64);
    (d, b1 | b2)
}
