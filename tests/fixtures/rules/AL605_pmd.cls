public with sharing class AL605_pmd {
    void m(Blob data, String s) {
        Blob k1 = Blob.valueOf('0000000000000000');
        Blob k2 = k1;
        Blob k3 = EncodingUtil.base64Decode('AAAA');
        Blob k4 = Blob.valueOf(s);
        // Like PMD: variables aren't followed through other variables, and any
        // Blob.valueOf initializer counts.
        Crypto.encryptWithManagedIV('AES128', k2, data);
        Crypto.encryptWithManagedIV('AES128', k3, data);
        Crypto.encryptWithManagedIV('AES128', k4, data); // expect: AL605
        // Any call with a literal first argument counts.
        Crypto.encryptWithManagedIV('AES128', EncodingUtil.base64Decode('AAAA'), data); // expect: AL605
        Crypto.encryptWithManagedIV('AES128', Blob.valueOf(s), data);
        Crypto.encryptWithManagedIV('AES128', Blob.valueOf('a' + s), data);
        Crypto.encryptWithManagedIV('AES128', foo(s, 'x'), data);
    }
}
