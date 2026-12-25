const GF2_DIM: usize = 32;

#[inline]
fn gf2_matrix_times(mat: &[u32; GF2_DIM], mut vec: u32) -> u32 {
    let mut sum = 0u32;
    let mut idx = 0usize;
    while vec != 0 {
        if (vec & 1) != 0 {
            sum ^= mat[idx];
        }
        vec >>= 1;
        idx += 1;
    }
    sum
}

#[inline]
fn gf2_matrix_square(square: &mut [u32; GF2_DIM], mat: &[u32; GF2_DIM]) {
    for n in 0..GF2_DIM {
        square[n] = gf2_matrix_times(mat, mat[n]);
    }
}

#[allow(dead_code)]
pub fn crc32_combine(mut crc1: u32, crc2: u32, mut len2: u64) -> u32 {
    if len2 == 0 {
        return crc1;
    }
    let mut even = [0u32; GF2_DIM];
    let mut odd = [0u32; GF2_DIM];
    odd[0] = 0xEDB8_8320;
    let mut row = 1u32;
    for slot in odd.iter_mut().skip(1) {
        *slot = row;
        row <<= 1;
    }
    gf2_matrix_square(&mut even, &odd);
    gf2_matrix_square(&mut odd, &even);
    loop {
        gf2_matrix_square(&mut even, &odd);
        if (len2 & 1) != 0 { crc1 = gf2_matrix_times(&even, crc1); }
        len2 >>= 1;
        if len2 == 0 { break; }
        gf2_matrix_square(&mut odd, &even);
        if (len2 & 1) != 0 { crc1 = gf2_matrix_times(&odd, crc1); }
        len2 >>= 1;
        if len2 == 0 { break; }
    }
    crc1 ^ crc2
}

#[inline]
pub fn crc32_fast(data: &[u8]) -> u32 {
    crc32fast::hash(data)
}
