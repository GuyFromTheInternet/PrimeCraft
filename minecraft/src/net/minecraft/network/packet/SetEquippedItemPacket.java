package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class SetEquippedItemPacket extends Packet {
    public int entity;
    public int slot;
    public int item;
    public int auxValue;

    public void read(DataInputStream dis) throws IOException {
        this.entity = dis.readInt();
        this.slot = dis.readShort();
        this.item = dis.readShort();
        this.auxValue = dis.readShort();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeInt(this.entity);
        dos.writeShort(this.slot);
        dos.writeShort(this.item);
        dos.writeShort(this.auxValue);
    }

    public void handle(PacketListener listener) {
        listener.handleSetEquippedItem(this);
    }

    public int getEstimatedSize() {
        return 8;
    }
}
