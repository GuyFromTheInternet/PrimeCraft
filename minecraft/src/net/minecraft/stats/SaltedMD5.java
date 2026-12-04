package net.minecraft.stats;

import java.math.BigInteger;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;

public class SaltedMD5 {
    private String salt;

    public SaltedMD5(String salt) {
        this.salt = salt;
    }

    public String hash(String str) {
        try {
            String salted = this.salt + str;
            MessageDigest digest = MessageDigest.getInstance("MD5");
            digest.update(salted.getBytes(), 0, salted.length());
            return new BigInteger(1, digest.digest()).toString(16);
        } catch (NoSuchAlgorithmException e) {
            throw new RuntimeException(e);
        }
    }
}
