public with sharing class AL603 {
    private static final String INSECURE = 'http://example.com';
    void m(HttpRequest req) {
        req.setEndpoint('http://example.com/api'); // expect: AL603
        req.setEndpoint('HTTP://example.com' + '/api'); // expect: AL603
        req.setEndpoint(INSECURE); // expect: AL603
        req.setEndpoint('https://example.com');
        req.setEndpoint('callout:My_Named_Cred/api');
    }
}
