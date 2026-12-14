public with sharing class AL604 {
    void m(HttpRequest req, String token) {
        req.setHeader('Authorization', 'Bearer ' + token); // expect: AL604
        req.setHeader('authorization', token); // expect: AL604
        req.setHeader('Authorization', '{!$Credential.AuthorizationHeaderValue}');
        req.setHeader('Content-Type', 'application/json');
    }
}
