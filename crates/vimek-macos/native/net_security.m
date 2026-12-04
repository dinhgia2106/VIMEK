// macOS NSURLSession HTTPS networking, Keychain-backed AES-256-CBC + HMAC-SHA256 data sealing
// (for anonymous insights storage), SecRandomCopyBytes RNG, and dlopen probing for ONNX Runtime.

#import <CommonCrypto/CommonCryptor.h>
#import <CommonCrypto/CommonDigest.h>
#import <CommonCrypto/CommonHMAC.h>
#import <Foundation/Foundation.h>
#import <Security/Security.h>
#import <dlfcn.h>
#import <stdlib.h>
#import <string.h>
#import "vimek_bridge.h"

// ---------------------------------------------------------------- HTTPS via NSURLSession

static NSURLSessionConfiguration *vimek_http_config(uint32_t timeout_ms, double resource_timeout_sec) {
    NSURLSessionConfiguration *cfg = [NSURLSessionConfiguration ephemeralSessionConfiguration];
    cfg.TLSMinimumSupportedProtocolVersion = tls_protocol_version_TLSv12;
    double reqSec = (double)timeout_ms / 1000.0;
    cfg.timeoutIntervalForRequest = reqSec > 0.0 ? reqSec : 30.0;
    cfg.timeoutIntervalForResource = resource_timeout_sec > 0.0 ? resource_timeout_sec : cfg.timeoutIntervalForRequest;
    return cfg;
}

@interface VimekDataDelegate : NSObject <NSURLSessionDataDelegate>
@property (nonatomic, assign) size_t maxBytes;
@property (nonatomic, strong) NSMutableData *buffer;
@property (nonatomic, assign) NSInteger statusCode;
@property (nonatomic, assign) BOOL overflowed;
@property (nonatomic, strong) NSError *error;
@property (nonatomic, strong) dispatch_semaphore_t done;
@end

@implementation VimekDataDelegate

- (void)URLSession:(NSURLSession *)session
          dataTask:(NSURLSessionDataTask *)dataTask
didReceiveResponse:(NSURLResponse *)response
 completionHandler:(void (^)(NSURLSessionResponseDisposition disposition))completionHandler {
    (void)session;
    (void)dataTask;
    if ([response isKindOfClass:[NSHTTPURLResponse class]]) {
        self.statusCode = ((NSHTTPURLResponse *)response).statusCode;
    }
    if (response.expectedContentLength > 0 && (uint64_t)response.expectedContentLength > (uint64_t)self.maxBytes) {
        self.overflowed = YES;
        completionHandler(NSURLSessionResponseCancel);
        return;
    }
    completionHandler(NSURLSessionResponseAllow);
}

- (void)URLSession:(NSURLSession *)session
          dataTask:(NSURLSessionDataTask *)dataTask
    didReceiveData:(NSData *)data {
    (void)session;
    if (self.overflowed) {
        return;
    }
    if (data.length > self.maxBytes || self.buffer.length > self.maxBytes - data.length) {
        self.overflowed = YES;
        [dataTask cancel];
        return;
    }
    [self.buffer appendData:data];
}

- (void)URLSession:(NSURLSession *)session task:(NSURLSessionTask *)task didCompleteWithError:(NSError *)error {
    (void)session;
    (void)task;
    self.error = error;
    dispatch_semaphore_signal(self.done);
}

@end

int32_t vimek_mac_http_request(
    const char *method,
    const char *url_utf8,
    const char *headers_json,
    const uint8_t *body,
    size_t body_len,
    size_t max_bytes,
    uint32_t timeout_ms,
    VimekHttpResult *out
) {
    if (!method || !url_utf8 || !out) {
        return 0;
    }
    memset(out, 0, sizeof(*out));
    @autoreleasepool {
        NSString *urlStr = [NSString stringWithUTF8String:url_utf8];
        NSURL *url = urlStr ? [NSURL URLWithString:urlStr] : nil;
        if (!url || ![[url.scheme lowercaseString] isEqualToString:@"https"]) {
            return 0;
        }
        NSMutableURLRequest *req = [NSMutableURLRequest requestWithURL:url];
        req.HTTPMethod = [NSString stringWithUTF8String:method] ?: @"GET";
        [req setValue:@"VIMEK" forHTTPHeaderField:@"User-Agent"];

        if (headers_json && headers_json[0] != '\0') {
            NSData *hd = [[NSString stringWithUTF8String:headers_json] dataUsingEncoding:NSUTF8StringEncoding];
            NSDictionary *headers = hd ? [NSJSONSerialization JSONObjectWithData:hd options:0 error:nil] : nil;
            if ([headers isKindOfClass:[NSDictionary class]]) {
                for (NSString *k in headers) {
                    id v = headers[k];
                    if ([k isKindOfClass:[NSString class]] && [v isKindOfClass:[NSString class]]) {
                        [req setValue:v forHTTPHeaderField:k];
                    }
                }
            }
        }
        if (body && body_len > 0) {
            req.HTTPBody = [NSData dataWithBytes:body length:body_len];
        }

        VimekDataDelegate *delegate = [[VimekDataDelegate alloc] init];
        delegate.maxBytes = max_bytes;
        delegate.buffer = [NSMutableData data];
        delegate.done = dispatch_semaphore_create(0);

        NSOperationQueue *queue = [[NSOperationQueue alloc] init];
        queue.maxConcurrentOperationCount = 1;
        double sec = (double)timeout_ms / 1000.0;
        NSURLSession *session = [NSURLSession sessionWithConfiguration:vimek_http_config(timeout_ms, sec)
                                                              delegate:delegate
                                                         delegateQueue:queue];
        NSURLSessionDataTask *task = [session dataTaskWithRequest:req];
        [task resume];
        dispatch_semaphore_wait(delegate.done, DISPATCH_TIME_FOREVER);
        [session invalidateAndCancel];

        if (delegate.overflowed || delegate.error || delegate.statusCode <= 0) {
            return 0;
        }
        out->status = (int32_t)delegate.statusCode;
        if (delegate.buffer.length > 0) {
            uint8_t *buf = (uint8_t *)malloc(delegate.buffer.length);
            if (!buf) {
                return 0;
            }
            memcpy(buf, delegate.buffer.bytes, delegate.buffer.length);
            out->body = buf;
            out->body_len = delegate.buffer.length;
        }
        return 1;
    }
}

@interface VimekDownloadDelegate : NSObject <NSURLSessionDownloadDelegate>
@property (nonatomic, copy) NSString *destPath;
@property (nonatomic, assign) VimekProgressCallback progressCb;
@property (nonatomic, assign) void *userData;
@property (nonatomic, assign) BOOL succeeded;
@property (nonatomic, strong) dispatch_semaphore_t done;
@end

@implementation VimekDownloadDelegate

- (void)URLSession:(NSURLSession *)session
      downloadTask:(NSURLSessionDownloadTask *)downloadTask
      didWriteData:(int64_t)bytesWritten
 totalBytesWritten:(int64_t)totalBytesWritten
totalBytesExpectedToWrite:(int64_t)totalBytesExpectedToWrite {
    (void)session;
    (void)downloadTask;
    (void)bytesWritten;
    (void)totalBytesExpectedToWrite;
    if (self.progressCb && totalBytesWritten >= 0) {
        self.progressCb((uint64_t)totalBytesWritten, self.userData);
    }
}

- (void)URLSession:(NSURLSession *)session
      downloadTask:(NSURLSessionDownloadTask *)downloadTask
didFinishDownloadingToURL:(NSURL *)location {
    (void)session;
    NSHTTPURLResponse *http = [downloadTask.response isKindOfClass:[NSHTTPURLResponse class]]
        ? (NSHTTPURLResponse *)downloadTask.response
        : nil;
    if (!http || http.statusCode != 200) {
        self.succeeded = NO;
        return;
    }
    NSFileManager *fm = [NSFileManager defaultManager];
    NSURL *dst = [NSURL fileURLWithPath:self.destPath];
    [fm removeItemAtURL:dst error:nil];
    NSError *moveErr = nil;
    self.succeeded = [fm moveItemAtURL:location toURL:dst error:&moveErr];
}

- (void)URLSession:(NSURLSession *)session task:(NSURLSessionTask *)task didCompleteWithError:(NSError *)error {
    (void)session;
    (void)task;
    if (error) {
        self.succeeded = NO;
    }
    dispatch_semaphore_signal(self.done);
}

@end

int32_t vimek_mac_http_download(
    const char *url_utf8,
    const char *dest_path_utf8,
    VimekProgressCallback progress_cb,
    void *user_data,
    uint32_t timeout_ms
) {
    if (!url_utf8 || !dest_path_utf8) {
        return 0;
    }
    @autoreleasepool {
        NSString *urlStr = [NSString stringWithUTF8String:url_utf8];
        NSString *destPath = [NSString stringWithUTF8String:dest_path_utf8];
        NSURL *url = urlStr ? [NSURL URLWithString:urlStr] : nil;
        if (!url || !destPath || ![[url.scheme lowercaseString] isEqualToString:@"https"]) {
            return 0;
        }
        VimekDownloadDelegate *delegate = [[VimekDownloadDelegate alloc] init];
        delegate.destPath = destPath;
        delegate.progressCb = progress_cb;
        delegate.userData = user_data;
        delegate.done = dispatch_semaphore_create(0);

        NSOperationQueue *queue = [[NSOperationQueue alloc] init];
        queue.maxConcurrentOperationCount = 1;
        // Apply timeout_ms as per-read idle timeout and allow up to 1 hour total for large downloads.
        double resourceSec = MAX(3600.0, (double)timeout_ms / 1000.0);
        NSURLSession *session = [NSURLSession sessionWithConfiguration:vimek_http_config(timeout_ms, resourceSec)
                                                              delegate:delegate
                                                         delegateQueue:queue];
        NSMutableURLRequest *req = [NSMutableURLRequest requestWithURL:url];
        [req setValue:@"VIMEK" forHTTPHeaderField:@"User-Agent"];
        NSURLSessionDownloadTask *task = [session downloadTaskWithRequest:req];
        [task resume];
        dispatch_semaphore_wait(delegate.done, DISPATCH_TIME_FOREVER);
        [session invalidateAndCancel];
        return delegate.succeeded ? 1 : 0;
    }
}

// ---------------------------------------------------------------- Keychain + CommonCrypto sealing

static NSString *const kKeychainService = @"vn.grazt.vimek.insights";
static NSString *const kKeychainAccount = @"master-key-v1";
static const uint8_t kSealMagic[4] = {'V', 'M', 'K', 1};

static BOOL vimek_copy_existing_key(uint8_t keyOut[64], OSStatus *outStatus) {
    NSDictionary *query = @{
        (__bridge id)kSecClass: (__bridge id)kSecClassGenericPassword,
        (__bridge id)kSecAttrService: kKeychainService,
        (__bridge id)kSecAttrAccount: kKeychainAccount,
        (__bridge id)kSecReturnData: @YES,
        (__bridge id)kSecMatchLimit: (__bridge id)kSecMatchLimitOne,
    };
    CFTypeRef found = NULL;
    OSStatus st = SecItemCopyMatching((__bridge CFDictionaryRef)query, &found);
    if (outStatus) {
        *outStatus = st;
    }
    if (st == errSecSuccess && found && CFGetTypeID(found) == CFDataGetTypeID()) {
        NSData *data = (__bridge_transfer NSData *)found;
        if (data.length == 64) {
            memcpy(keyOut, data.bytes, 64);
            return YES;
        }
        return NO;
    }
    if (found) {
        CFRelease(found);
    }
    return NO;
}

static BOOL vimek_load_or_create_key(uint8_t keyOut[64]) {
    static NSObject *gKeychainLock = nil;
    static dispatch_once_t onceToken;
    dispatch_once(&onceToken, ^{
        gKeychainLock = [[NSObject alloc] init];
    });

    @synchronized (gKeychainLock) {
        OSStatus st = errSecSuccess;
        if (vimek_copy_existing_key(keyOut, &st)) {
            return YES;
        }
        // Only create a new key when none exists in Keychain. For any other error (locked
        // keychain, denied prompt, re-sign ACL mismatch), fail without wiping existing data.
        if (st != errSecItemNotFound) {
            return NO;
        }

        if (SecRandomCopyBytes(kSecRandomDefault, 64, keyOut) != errSecSuccess) {
            return NO;
        }
        NSData *keyData = [NSData dataWithBytes:keyOut length:64];
        NSDictionary *addQuery = @{
            (__bridge id)kSecClass: (__bridge id)kSecClassGenericPassword,
            (__bridge id)kSecAttrService: kKeychainService,
            (__bridge id)kSecAttrAccount: kKeychainAccount,
            (__bridge id)kSecValueData: keyData,
            (__bridge id)kSecAttrAccessible: (__bridge id)kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
        };
        OSStatus addSt = SecItemAdd((__bridge CFDictionaryRef)addQuery, NULL);
        if (addSt == errSecSuccess) {
            return YES;
        }
        if (addSt == errSecDuplicateItem) {
            return vimek_copy_existing_key(keyOut, NULL);
        }
        return NO;
    }
}

int32_t vimek_mac_protect_data(
    const uint8_t *plain,
    size_t len,
    uint8_t **out_ptr,
    size_t *out_len
) {
    if (!plain || !out_ptr || !out_len) {
        return 0;
    }
    *out_ptr = NULL;
    *out_len = 0;

    @autoreleasepool {
        uint8_t master[64];
        if (!vimek_load_or_create_key(master)) {
            return 0;
        }
        uint8_t iv[kCCBlockSizeAES128];
        if (SecRandomCopyBytes(kSecRandomDefault, sizeof(iv), iv) != errSecSuccess) {
            memset(master, 0, sizeof(master));
            return 0;
        }

        size_t cipherCap = len + kCCBlockSizeAES128;
        size_t totalCap = 4 + sizeof(iv) + cipherCap + CC_SHA256_DIGEST_LENGTH;
        uint8_t *buf = (uint8_t *)malloc(totalCap);
        if (!buf) {
            memset(master, 0, sizeof(master));
            return 0;
        }

        memcpy(buf, kSealMagic, 4);
        memcpy(buf + 4, iv, sizeof(iv));
        size_t cipherLen = 0;
        CCCryptorStatus cst = CCCrypt(
            kCCEncrypt,
            kCCAlgorithmAES,
            kCCOptionPKCS7Padding,
            master,
            kCCKeySizeAES256,
            iv,
            plain,
            len,
            buf + 4 + sizeof(iv),
            cipherCap,
            &cipherLen
        );
        if (cst != kCCSuccess) {
            memset(master, 0, sizeof(master));
            free(buf);
            return 0;
        }

        size_t macInputLen = 4 + sizeof(iv) + cipherLen;
        CCHmac(
            kCCHmacAlgSHA256,
            master + 32,
            32,
            buf,
            macInputLen,
            buf + macInputLen
        );
        memset(master, 0, sizeof(master));

        *out_ptr = buf;
        *out_len = macInputLen + CC_SHA256_DIGEST_LENGTH;
        return 1;
    }
}

int32_t vimek_mac_unprotect_data(
    const uint8_t *sealed,
    size_t len,
    uint8_t **out_ptr,
    size_t *out_len
) {
    if (!sealed || !out_ptr || !out_len) {
        return 0;
    }
    *out_ptr = NULL;
    *out_len = 0;

    size_t overhead = 4 + kCCBlockSizeAES128 + CC_SHA256_DIGEST_LENGTH;
    if (len < overhead || memcmp(sealed, kSealMagic, 4) != 0) {
        return 0;
    }

    @autoreleasepool {
        uint8_t master[64];
        if (!vimek_load_or_create_key(master)) {
            return 0;
        }
        size_t macOffset = len - CC_SHA256_DIGEST_LENGTH;
        uint8_t expectedMac[CC_SHA256_DIGEST_LENGTH];
        CCHmac(kCCHmacAlgSHA256, master + 32, 32, sealed, macOffset, expectedMac);

        // Constant-time MAC verification.
        uint8_t diff = 0;
        for (size_t i = 0; i < CC_SHA256_DIGEST_LENGTH; i++) {
            diff |= expectedMac[i] ^ sealed[macOffset + i];
        }
        if (diff != 0) {
            memset(master, 0, sizeof(master));
            return 0;
        }

        const uint8_t *iv = sealed + 4;
        const uint8_t *cipher = sealed + 4 + kCCBlockSizeAES128;
        size_t cipherLen = macOffset - (4 + kCCBlockSizeAES128);
        uint8_t *plain = (uint8_t *)malloc(cipherLen + kCCBlockSizeAES128);
        if (!plain) {
            memset(master, 0, sizeof(master));
            return 0;
        }

        size_t plainLen = 0;
        CCCryptorStatus cst = CCCrypt(
            kCCDecrypt,
            kCCAlgorithmAES,
            kCCOptionPKCS7Padding,
            master,
            kCCKeySizeAES256,
            iv,
            cipher,
            cipherLen,
            plain,
            cipherLen + kCCBlockSizeAES128,
            &plainLen
        );
        memset(master, 0, sizeof(master));
        if (cst != kCCSuccess) {
            free(plain);
            return 0;
        }

        *out_ptr = plain;
        *out_len = plainLen;
        return 1;
    }
}

int32_t vimek_mac_random_bytes(uint8_t *buf, size_t len) {
    if (!buf || len == 0) {
        return 0;
    }
    return SecRandomCopyBytes(kSecRandomDefault, len, buf) == errSecSuccess ? 1 : 0;
}

char *vimek_mac_dlopen_probe(const char *path_utf8) {
    if (!path_utf8) {
        return strdup("empty runtime path");
    }
    void *handle = dlopen(path_utf8, RTLD_NOW | RTLD_LOCAL);
    if (handle) {
        dlclose(handle);
        return NULL;
    }
    const char *err = dlerror();
    return strdup(err ? err : "dlopen failed");
}
