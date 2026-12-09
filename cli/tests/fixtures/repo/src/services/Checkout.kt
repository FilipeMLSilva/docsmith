package shop

interface Payable {
    fun pay(): Boolean
}

open class Base

class Checkout : Base(), Payable {
    override fun pay(): Boolean = true
}
