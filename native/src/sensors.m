#import <Foundation/Foundation.h>
#import <IOKit/IOKitLib.h>

// Only copy individual numeric readings. No serialized device registry or identifiers.
static id property(io_service_t service, NSString *key) {
    if (!service) return nil;
    return CFBridgingRelease(IORegistryEntryCreateCFProperty(
        service, (__bridge CFStringRef)key, kCFAllocatorDefault, 0));
}

void oin_read_sensors(int *gpu, int *thermal, double *watts) {
    @autoreleasepool {
        *thermal = (int)[NSProcessInfo processInfo].thermalState;
        io_service_t accelerator = IOServiceGetMatchingService(kIOMainPortDefault,
                                      IOServiceMatching("AGXAccelerator"));
        id stats = property(accelerator, @"PerformanceStatistics");
        if ([stats isKindOfClass:NSDictionary.class]) {
            id usage = stats[@"Device Utilization %"];
            if ([usage isKindOfClass:NSNumber.class]) *gpu = [usage intValue];
        }
        if (accelerator) IOObjectRelease(accelerator);

        io_service_t battery = IOServiceGetMatchingService(kIOMainPortDefault,
                                     IOServiceMatching("AppleSmartBattery"));
        id connected = property(battery, @"ExternalConnected");
        id voltage = property(battery, @"Voltage");
        id current = property(battery, @"InstantAmperage");
        if (battery) IOObjectRelease(battery);
        if ([connected isKindOfClass:NSNumber.class] && ![connected boolValue] &&
            [voltage isKindOfClass:NSNumber.class] && [current isKindOfClass:NSNumber.class]) {
            // mV × signed mA. Charging and missing data have no discharge reading.
            double mv = [voltage doubleValue];
            double ma = (double)[current longLongValue];
            if (mv > 0 && ma < 0) *watts = -mv * ma / 1000000.;
        }
    }
}
