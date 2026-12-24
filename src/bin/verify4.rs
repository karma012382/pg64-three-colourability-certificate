use halo2_proofs::{pasta::EqAffine, plonk::keygen_vk, poly::commitment::Params};
use pg64_plane4::*;
fn main() {
    let mut a = std::env::args_os().skip(1);
    let file = a.next().expect("specify proof path");
    let test = match a.next() {
        None => false,
        Some(x) if x == "--test" => true,
        _ => panic!("unknown option"),
    };
    assert!(a.next().is_none());
    let params: Params<EqAffine> = Params::new(K);
    let vk = keygen_vk(&params, &Colouring::default()).unwrap();
    assert!(std::fs::metadata(&file).unwrap().len() <= 65536);
    let proof = std::fs::read(file).unwrap();
    if !check(&params, &vk, &proof) {
        eprintln!("REJECT");
        std::process::exit(1)
    }
    println!("ACCEPT PG(6,4) three-colourability");
    if test {
        for i in [0, proof.len() / 2, proof.len() - 1] {
            let mut f = proof.clone();
            f[i] ^= 1;
            assert!(!check(&params, &vk, &f));
        }
        assert!(!check(&params, &vk, &proof[..proof.len() - 1]));
        let mut extra = proof;
        extra.push(0);
        assert!(!check(&params, &vk, &extra));
        println!("5 negative checks passed");
    }
}
