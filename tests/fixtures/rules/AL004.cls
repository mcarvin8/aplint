public class Example {
    String password = 'example-value'; // expect: AL004
    String title = 'example-value';
    Blob privateKey = EncodingUtil.base64Decode('sample' + 'example'); // expect: AL004, AL004
    String encryptionAlgorithm = 'AES128';
    String secret = settings.get('settingName');
    String shortToken = 'abc';
    String longToken = 'abcd'; // expect: AL004
    SecretKey secretKey = new SecretKey('example-value'); // expect: AL004
}
