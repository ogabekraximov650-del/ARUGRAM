/*
 * UZ: Zamonaviy so'rov (TObj) ni eski so'rov oqimiga joylash uchun o'ram.
 * EN: Wrapper that lets a modern request (TObj) travel through the old request pipeline.
 * RU: Obertka, chtoby sovremennyj zapros (TObj) shel cherez staryj konvejer zaprosov.
 */
package org.telegram.tl2;

import org.telegram.messenger.TLObject;
import org.telegram.messenger.AbsSerializedData;

public class ModernRequest extends TLObject {
    public TObj obj;

    public ModernRequest(TObj obj) {
        this.obj = obj;
    }

    @Override
    public void serializeToStream(AbsSerializedData stream) {
        Codec.write(stream, obj);
    }

    @Override
    public int layer() {
        return 0;
    }
}
