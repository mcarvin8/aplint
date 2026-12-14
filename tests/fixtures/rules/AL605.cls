public with sharing class AL605 {
    private static final Blob KEY = Blob.valueOf('0000000000000000');
    void m(Blob data, Blob goodKey) {
        Blob iv = Blob.valueOf('1111111111111111');
        Crypto.encrypt('AES128', KEY, iv, data); // expect: AL605, AL605
        Crypto.decrypt('AES128', goodKey, Blob.valueOf('2222222222222222'), data); // expect: AL605
        Crypto.encryptWithManagedIV('AES128', Blob.valueOf('3333333333333333'), data); // expect: AL605
        Crypto.encryptWithManagedIV('AES128', goodKey, data);
        Crypto.encrypt('AES128', Crypto.generateAesKey(128), Crypto.generateAesKey(128), data);
    }
    private static Blob shadow = Blob.valueOf('4444444444444444');
    void n(Blob shadow, Blob data) {
        // The parameter, not the hardcoded field.
        Crypto.encryptWithManagedIV('AES128', shadow, data);
    }
}
