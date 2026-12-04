package uz.arumediatv.com.data

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class AnonPathsTest {
    @Test fun sessionlessPathsKeepSignature() {
        assertTrue(AnonPaths.signRequired("Bearer abc", "/api/seasons"))
        assertTrue(AnonPaths.signRequired("Bearer abc", "/api/play/vd~x"))
        assertTrue(AnonPaths.signRequired(null, "/api/sync"))
        assertTrue(AnonPaths.signRequired("", "/api/tg/deliver"))
        assertTrue(AnonPaths.signRequired("Bearer ", "/api/vd/info"))
    }

    @Test fun sessionPathsSkipSignature() {
        assertFalse(AnonPaths.signRequired("Bearer abc", "/api/sync"))
        assertFalse(AnonPaths.signRequired("Bearer abc", "/api/tg/deliver"))
        assertFalse(AnonPaths.signRequired("Bearer abc", "/api/vd/info"))
        assertFalse(AnonPaths.signRequired("Bearer abc", "/api/billing/create"))
    }
}
