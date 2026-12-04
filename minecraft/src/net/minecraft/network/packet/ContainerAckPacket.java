package net.minecraft.network.packet;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;

public class ContainerAckPacket extends Packet {
    public int containerId;
    public short uid;
    public boolean accepted;

    public ContainerAckPacket() {
    }

    public ContainerAckPacket(int containerId, short uid, boolean accepted) {
        this.containerId = containerId;
        this.uid = uid;
        this.accepted = accepted;
    }

    public void handle(PacketListener listener) {
        listener.handleContainerAck(this);
    }

    public void read(DataInputStream dis) throws IOException {
        this.containerId = dis.readByte();
        this.uid = dis.readShort();
        this.accepted = dis.readByte() != 0;
    }

    public void write(DataOutputStream dos) throws IOException {
        dos.writeByte(this.containerId);
        dos.writeShort(this.uid);
        dos.writeByte(this.accepted ? 1 : 0);
    }

    public int getEstimatedSize() {
        return 4;
    }
}
