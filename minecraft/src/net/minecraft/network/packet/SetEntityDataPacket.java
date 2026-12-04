package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.util.List;
import net.minecraft.world.entity.SynchedEntityData;

public class SetEntityDataPacket extends Packet {
    public int id;
    private List<SynchedEntityData.DataItem> packedItems;

    public void read(DataInputStream dis) throws IOException {
        this.id = dis.readInt();
        this.packedItems = SynchedEntityData.unpack(dis);
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.id);
        SynchedEntityData.pack(this.packedItems, dos);
    }

    public void handle(PacketListener listener) {
        listener.handleSetEntityData(this);
    }

    public int getEstimatedSize() {
        return 5;
    }

    public List<SynchedEntityData.DataItem> getUnpackedData() {
        return this.packedItems;
    }
}
