public with sharing class AL603 {
    private static final String INSECURE = 'http://example.com';
    void m(HttpRequest req) {
        req.setEndpoint('http://example.com/api'); // expect: AL603
        req.setEndpoint('HTTP://example.com' + '/api'); // expect: AL603
        req.setEndpoint(INSECURE); // expect: AL603
        req.setEndpoint('https://example.com');
        req.setEndpoint('callout:My_Named_Cred/api');
        req.setEndpoint(('http://example.com')); // expect: AL603
        req.setEndpoint(base + 'http://example.com');
        // Variables are followed up to 4 deep, and cycles end.
        String a1 = 'http://example.com', a2 = a1, a3 = a2, a4 = a3, a5 = a4;
        req.setEndpoint(a4); // expect: AL603
        req.setEndpoint(a5);
        String loop = loop + '/x';
        req.setEndpoint(loop);
    }
}
