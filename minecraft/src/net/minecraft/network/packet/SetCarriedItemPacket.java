package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class SetCarriedItemPacket extends Packet {
    public int slot;

    public SetCarriedItemPacket() {
    }

    public SetCarriedItemPacket(int slot) {
        this.slot = slot;
    }

    public void read(DataInputStream dis) throws IOException {
        this.slot = dis.readShort();
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeShort(this.slot);
    }

    public void handle(PacketListener listener) {
        listener.handleSetCarriedItem(this);
    }

    public int getEstimatedSize() {
        return 2;
    }
}
